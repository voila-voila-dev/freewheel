# SRTLA capture lab

A Linux container that runs **upstream** `srtla_send` and `srtla_rec` (pinned commit) with a
real SRT stream over emulated cellular links, and captures what they put on the wire. It is how
[`docs/technical/protocol/srtla.md`](../../docs/technical/protocol/srtla.md) was written, and
the reference our own receiver and sender will be measured against.

Upstream is AGPL-3.0: this lab only *runs* it. Nothing from it is copied into freewheel.

## Topology

Three network namespaces, one veth pair per modem on each side:

```
box                          net (the cellular networks)                  server
ffmpeg → SRT caller →        b<k> ◀─ downlink netem      uplink netem ─▶ s<k>   srtla_rec :5000
srtla_send :6001 ─ m<k> ──── 10.<k>.0.1                        10.100.<k>.1 ── n<k>   → SRT listener
   10.<k>.0.2 (source routing per modem)                                       receiver 10.200.0.1
```

- `tc netem` in `net` shapes each link and direction separately: delay, rate, queue, loss
  (random or Gilbert-Elliott bursts), jitter, reordering, total cuts.
- Optional carrier NAT (iptables SNAT in `net`) to emulate 4G CGNAT port changes.
- Two captures per run: `box` (what the sender really sent, including into dead links) and
  `server` (what made it through).

## Scenarios

One file per scenario in `scenarios/`; `run-scenario --list` prints them.

| Family | Scenarios |
|---|---|
| Baseline | `steady`, `four-links`, `asymmetric-links`, `low-bitrate`, `congested`, `long-run` (10 min) |
| Link quality | `random-loss`, `burst-loss`, `jitter-reordering`, `bufferbloat`, `latency-spike`, `varying-bandwidth` |
| Outages | `link-drop` (10 s dead zone), `link-drop-long` (20 s), `link-flapping`, `modem-unplugged`, `uplink-only-drop`, `downlink-only-drop`, `all-links-drop` (6 s tunnel), `all-links-lost` (25 s) |
| Real conditions | `real-ride` (2 min, everything at once), `trace-city` and `trace-drive` (recorded LTE uplinks replayed, see below) |
| Addressing | `same-carrier`, `nat-rebinding`, `address-change`, `link-added`, `link-removed` |
| Lifecycle | `cold-start`, `receiver-restart`, `sender-restart`, `srt-server-restart` |
| Bench | `throughput` (50 Mbit/s, clean links), `aggregation` (12 Mbit/s over 2 × 8 Mbit/s) |
| Limits and abuse | `too-many-links` (9 for 8 allowed), `two-senders`, `group-limit` (200 fake groups), `hostile-packets`, `group-hijack` (sniffed group id) |

A scenario sets `LINKS` (how many modems) and defines `run()` with the building blocks of
`lib/`: `start_all`, `cut_link`, `restore_link`, `shape_link`, `unplug_modem`, `carrier_nat`,
`shared_carrier_nat`, `reload_sender_links`, `stop_receiver`, `sample_memory`, `send_hex`,
`start_eavesdropping`… Every action calls `mark`, so the analyser
can place it on the timeline.

## Running

```sh
labs/srtla-capture/run-all.sh            # every scenario, 4 at a time (~13 min)
labs/srtla-capture/run-all.sh 1 steady   # one scenario
cargo run --release -p packet-capture --bin analyze-srtla-capture -- .cache/srtla-captures           # summary table
cargo run --release -p packet-capture --bin analyze-srtla-capture -- .cache/srtla-captures link-drop # one scenario
cargo test --release -p packet-capture --test lab                                                    # characterisation tests
```

### Against our receiver

```sh
RECEIVER=freewheel labs/srtla-capture/run-all.sh                     # → .cache/srtla-captures-freewheel-receiver/
FREEWHEEL_CAPTURES_DIR=$PWD/.cache/srtla-captures-freewheel-receiver cargo test --release -p packet-capture --test lab
```

### Against our sender

```sh
SENDER=freewheel labs/srtla-capture/run-all.sh                       # → .cache/srtla-captures-freewheel-sender/
FREEWHEEL_CAPTURES_DIR=$PWD/.cache/srtla-captures-freewheel-sender cargo test --release -p packet-capture --test lab
```

`run-all.sh` builds `bonding-receiver` and `bonding-sender` for Linux in
`rust:1.94.0-slim-trixie` (the lab's Debian), mounts them at `/opt/freewheel`, and the
scenarios start ours in place of `srtla_rec` (`RECEIVER=freewheel`) or `srtla_send`
(`SENDER=freewheel`), with the same command line. One side changed at a time is an interop
test ("upstream sender → our receiver", "our sender → upstream receiver"); both set gives
Rust ↔ Rust in `.cache/srtla-captures-freewheel/` (CI job `rust-to-rust`).

Leave the machine idle while it runs: an overloaded host paces the encoders unevenly and the
measurements drift.

Runs need `docker run --privileged` (network namespaces, tc, iptables). Each run writes to
`.cache/srtla-captures/` (never committed): `<scenario>.box.pcap`, `.server.pcap`, `.marks`,
the received video `.ts`, what was sent `.sent.<k>.ts`, the frame digests `.frames`, the SRT listener statistics `.srt-stats.json` and every process log.

### End-to-end, frame by frame

The encoder starts once the SRT caller is connected (except in `cold-start` and `group-limit`, which are about video lost before), so a slow handshake does not cost the first GOP. It also writes what it sends to `<scenario>.sent.1.ts`. At the end of a run, both it and
the received `<scenario>.ts` are hashed per compressed video frame (`ffmpeg -copyts -c copy -f
framemd5` → `.sent.1.frames`, `.received.frames`), and `FrameCheck` compares them by timestamp:
intact, damaged (arrived different or not at all), late start (before the SRT connection was up)
and cut (after the last frame that arrived), plus the longest gap.

```sh
cargo test --release -p packet-capture --test end_to_end -- --nocapture   # any captures directory, via FREEWHEEL_CAPTURES_DIR
```

`tests/end_to_end.rs` holds one limit per scenario. Unlike the characterisation tests they are
requirements: every combination must meet them, and CI checks all four.

### Adaptive encoder (M1b step 5)

With `SENDER=transport`, the stream comes from `lab-encoder` (`crates/h264-encoder`, libx264)
instead of ffmpeg's own libx264: ffmpeg makes the raw test pattern, `lab-encoder` encodes it at
the bitrate `bitrate_control::Controller` picks from the capacity reports `freewheel-sender`
sends it (`/tmp/freewheel-capacity.1.sock`), and ffmpeg puts it in MPEG-TS. `ENCODER=fixed` keeps
ffmpeg's fixed bitrate with our transport (step 3), `ENCODER=adaptive` forces the other.
It encodes as ffmpeg does but holds the bitrate by the VBV buffer alone (capped CRF): x264's
average bitrate mode took ~10 s to follow a raise (`decisions.md`).
Every bitrate it takes is a mark, `encoder bitrate <bit/s>`; `LAB_ENCODER_LOG_REPORTS=1` marks
every report too. The audio comes from its own ffmpeg, live, through a FIFO (`decisions.md`).

### Recording upload (M1b step 6)

`RECORDING=1`, with `SENDER=transport RECEIVER=transport`, adds the background class: the box
records a file of random bytes growing at a constant rate while the stream runs (a camera's
full-quality file), `freewheel-sender` uploads it on the links' spare capacity and
`freewheel-receiver` writes its copy. After the stream, the links stay as they are for the drain
time, or until the copy is whole; then the copy is compared with the recording byte for byte.
Off by default: a bare run is as before. A scenario may set `RECORDING=0` itself to opt out.

| Variable | What | Default |
|---|---|---|
| `RECORDING` | `1`: record and upload | `0` |
| `RECORDING_BPS` | the recording's rate, in bit/s | `6000000` (2× the live ceiling) |
| `RECORDING_DRAIN_S` | how long the links stay up after the stream, in seconds | empty: as long as the stream ran |
| `FREEWHEEL_RECORDING_*` | the sender's and the receiver's own settings (`RecordingSettings` of `bonding-sender` and `bonding-receiver`), passed through | theirs |

How (`lib/recording.sh`): once SRT is connected, stream 1's recording is written from
`/dev/urandom` through `pv` at the rate into `/tmp/freewheel-box-recordings.1/recording.bin`, as
long as the stream; `freewheel-sender` gets that directory in `FREEWHEEL_RECORDINGS_DIR`, `freewheel-receiver`
`FREEWHEEL_RECORDING_DIR=/tmp/freewheel-recordings` (the copy is
`<box public key>/<recording id>.partial`, renamed `.recording` once whole). Once written, a watcher `cmp`s the copy
every 0.5 s. After the scenario's `run`, the lab waits for it (the links stay as they are), then
`recording-check` (`crates/packet-capture`, built and mounted by `run-all.sh`) writes
`<scenario>.recording` (`recording_bytes=… copy_bytes=… identical_bytes=…`) and both files are
deleted. Marks: `recording 1 started …`, `recording 1 written <bytes> bytes` (the stream's end),
then `recording 1 delivered` or `recording 1 drain over`, and `recording 1 compared: …`.
`LabRun` reads them: `recording` and `recording_whole_after_s`.

### Uploads that survive anything (M1b step 9)

`labs/srtla-capture/uploads.sh [parallel=2]` runs the scenarios marked `NEEDS_UPLOAD=1`, which a
bare `run-all.sh` leaves out, and fails unless each one ends well (→ `.cache/uploads/`):

| Scenario | What happens |
|---|---|
| `evening` | three recordings wait, no stream; the modems appear, then the server |
| `box-reboot` | `kill -9` on the sender three times during a stream, a new recording at each start |
| `server-crash` | `kill -9` on the receiver twice during a stream, the second time for 12 s |
| `random-crashes` | either side or both, at random for a minute; the mark `kills seed <n>` gives the seed, `KILLS_SEED=<n>` draws the same kills again |

The verdict (`expect_all_safe`, `lib/uploads.sh`): the lab waits until the box itself says all is
safe (`freewheel-upload-status`), then compares every recording with the server's copies at once.
`<scenario>.uploads` holds what the box said, then `OK` or `FAIL …`.

### Encryption (M1b step 7)

With `SENDER=transport RECEIVER=transport`, our transport encrypts (wire format v1,
`docs/technical/protocol/freewheel.md`, "Wire format v1"), as the binaries do by default. Each run
makes its keys with `freewheel-keygen` (built and mounted by `run-all.sh`) in
`/tmp/freewheel-keys`: a server key, one key per sender (up to 4), and the senders' public keys in
the receiver's authorised list. A bare run needs nothing. Mark: `keys made`.

| Variable | What | Default |
|---|---|---|
| `FREEWHEEL_PLAINTEXT` | `1`: both sides in clear (v0), no keys | `0` |
| `FREEWHEEL_CIPHER` | `chacha20poly1305` or `aes256gcm`, both sides | `chacha20poly1305` |
| `FREEWHEEL_REPLAY_WINDOW_PACKETS` | the receiver's replay window per session, in packets | `8192` |

The sender gets `FREEWHEEL_PRIVATE_KEY=/tmp/freewheel-keys/box.<s>.key` and
`FREEWHEEL_SERVER_PUBLIC_KEY=/tmp/freewheel-keys/server.key.pub`, the receiver
`FREEWHEEL_PRIVATE_KEY=/tmp/freewheel-keys/server.key` and
`FREEWHEEL_AUTHORIZED_KEYS=/tmp/freewheel-keys/authorized`. A side in one mode reads nothing of
the other's: `FREEWHEEL_PLAINTEXT` goes to both.

### Frame times and latency

`frame-times` (`crates/packet-capture`, built for Linux by `run-all.sh` and mounted with ours)
dates every video frame on both ends, on the host's clock: on the box, from a capture of the
encoder's UDP output to its SRT caller (`<scenario>.stream.pcap`, deleted once read →
`.sent.1.times`); on the server, behind the SRT listener, as its output is written
(`.received.times`). A frame's time is when its last byte went by. `LabRun::latency` pairs them
over the intact frames: median, 99th percentile and worst, encoder to server, SRT's 2 s buffer
included.

### Recorded traces

`trace-city` and `trace-drive` replay recorded LTE uplinks (Mahimahi's, GPL-3.0: downloaded by
`run-all.sh` into `.cache/traces/`, never committed) with `replay_trace` (`lib/traces.sh`): each
second, the link's `netem` rate becomes the capacity the trace had that second; a second without
any delivery opportunity drops everything. Delay (40 ms) and modem queue (100 packets) are ours:
the traces do not record them. `trace-drive` picks windows with dead seconds on all three links.

### Bench

```sh
labs/srtla-capture/bench.sh [runs=3] [parallel=1]                                     # → .cache/srtla-bench/
cargo run --release -p packet-capture --bin bench-srtla -- .cache/srtla-bench           # table + gate
```

Each sender against upstream's receiver (upstream, ours, irlserver/srtla_send at a pinned
commit, built in the `bench` image target), and each receiver behind upstream's sender, on four
scenarios: `steady` (3 Mbit/s video), `throughput` (50 Mbit/s of SRT on clean links: CPU and
delivery), `aggregation` (12 Mbit/s over two 8 Mbit/s links: only bonding carries it) and
`link-drop` (recovery). The lab marks the CPU time and peak memory (`VmHWM`) of the sender and
the receiver at the end of every run.

Other work on the host only adds CPU and memory and takes delivered bytes away, so the summary
keeps the best run for those; recovery varies by itself and keeps the median. The gate fails if
our sender or receiver is behind upstream's: delivered −2 points, CPU +10 % + 30 ms, memory
+25 % or +1 MiB, gap +200 ms, damaged frames +10, restored share −10 points. CI jobs
`srtla-runs` (two dedicated ARM64 runners, `SCENARIOS="<scenario>…"`) then `srtla-bench` (the gate):
a busy laptop is not a bench.

### Transport bench (M1b)

```sh
labs/srtla-capture/bench-transport.sh [runs=3] [parallel=1] [receiver/sender…]           # → .cache/transport-bench/
cargo run --release -p packet-capture --bin bench-transport -- .cache/transport-bench    # table
cargo run --release -p packet-capture --bin bench-transport -- .cache/transport-bench --gate <receiver>-<sender>
```

The measures M1b is judged on (`docs/technical/protocol/freewheel.md`, "How we decide"), per
scenario: frames lost or damaged, longest gap, intact video (kbit/s of the frames that arrived
with exactly the encoder's bytes, over the stream's duration: what a viewer could watch),
delivered bitrate (every byte the SRT listener wrote, damaged frames and audio included: for
information only), encoder-to-server latency p50 / p99, and on `link-drop` the restored link's share of
the data packets 15–25 s after it came back (from the box capture; our transport's packets are
unwrapped to count their SRT data, or, sealed, counted as live data from their clear header). Scenarios: `link-drop`, `burst-loss`,
`varying-bandwidth`, `all-links-drop`, `real-ride`, `trace-city`, `trace-drive`. Default pairs:
the baseline (upstream ↔ upstream), our compatibility mode (Rust ↔ Rust) and irlserver; each
candidate joins as one more pair. Median of the runs for every measure. `--gate` fails unless
the candidate does at least as well as the baseline on every scenario (slack: frames lost +5 %
or +3 frames, whichever is more, 2 % less intact video, +20 ms p50, +50 ms p99), loses fewer frames
overall, and gives a restored link at least 90 % of an even split (45 % on `link-drop`) and the baseline's share. The
frame slack is for scenarios where the links cannot carry the stream (`real-ride`, two of three
links cut): every transport loses the same seconds there, and the count is a coin toss.
**Recording delivered** (M1b step 6): our transport runs twice, as it does by default
(`transport/transport`, no upload: what `--gate` judges against the baseline) and with the
recording upload on (`transport/transport+recording`, `RECORDING=1`). The upload is a feature on
top, off by default, so the transport is judged without it (Emilien, 2026-11-24); `--recording
transport-transport+recording` fails unless every scenario got the whole recording in every run.
The column reads `100 % in <s> s` when every run got it byte for byte (median time after the
stream ended), else the worst run's share and how many runs were whole; `–` without a recording.
CI jobs `transport-runs` (nine machines, `RUN=<n>` and `SCENARIOS="<scenario>…"`; in one run of a
scenario, every combination on the same one) then `transport-bench` (all of them judged together).

A second table says why frames were lost (`packet_capture::LossCauses`), so the next mechanism
goes where the frames are: **capacity** (the links together carried less than the stream that
second, the one before or the one after), **recovery** (2–5 s after such a second, nothing lost
on the way: the stream catching up), **isolated loss** (a packet of the frame lost on a link
with random or bursty loss while capacity sufficed: what FEC repairs), **link down** (sent into
a cut or dead link), **queue** (lost on a link that drops nothing at random) and **late**
(everything arrived, too late). Capacity comes from the lab's marks: `shape_link` and every
second of a trace replay write `netem link <k> <up|down|both>: <netem arguments>`; the stream's
demand is the encoder's frame sizes × 1.18 (TS with the audio, SRT, our header, UDP/IP/Ethernet, measured on
`trace-city`). Runs from before those marks (2026-11-22) get no second table.

`crates/packet-capture/tests/lab/` holds one characterisation test per scenario: what upstream
does there, measured on its captures. They are skipped when the lab has not been run, and
required in CI (`FREEWHEEL_REQUIRE_CAPTURES=1`).

`crates/packet-capture/tests/fixtures/steady-start.pcap` is the first 120 packets of a `steady`
run, committed so the basic wire facts are checked on every build, without Docker.

Long scenarios set `CAPTURE_SNAPLEN` to keep only headers (the analyser handles truncated
frames). Still missing: adaptive encoder bitrate, duplicated or corrupted packets, small MTU,
IPv6, and replays of 4G traces recorded on the bike (public LTE traces are replayed already).

It runs anywhere Docker runs. On a Mac, OrbStack runs it as native ARM64 Linux, like the box.
