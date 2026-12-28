# Benchmarks

`bun run bench` measures, compares with `baseline.<platform>.json`, and fails on a regression.
`bun run bench --update` records the current numbers as the new baseline (commit it).

One baseline per platform (`darwin-arm64`, `linux-arm64`…): sizes and instruction counts differ
between them. The CI gate uses `linux-arm64`, the same platform as the box; produce it in an
OrbStack Linux VM (`orb`), which is ARM64 on Apple Silicon.

| Metric | How | Gate |
|---|---|---|
| `size.binary.hot-paths.bytes` | file size, `size-report` profile | +2 % or +16 KiB |
| `size.crate.<crate>.bytes` | `nm --print-size`, summed per crate | +2 % or +16 KiB |
| `instructions.<benchmark>.per_packet` | Cachegrind, two runs, difference / extra packets | +2 % |
| `size.agent.bytes` | `bun build --compile` ARM64 executable | +3 % |
| allocations per packet | `crates/benchmarks/tests/zero_allocations.rs` | must be 0 (test) |

Instruction counts need Valgrind (Linux): CI runs them on a native ARM64 runner.
`results.json` is the last run, not committed.

## SRTLA bonding, end to end

`labs/srtla-capture/bench.sh` then `bench-srtla` (CI job `srtla-bench`, native ARM64 runner):
each sender against upstream's receiver, each receiver behind upstream's sender, 3 runs. Best run
for CPU, memory and delivery (a busy host only makes them worse), median for recovery. The gate
fails if ours is behind upstream; method in `labs/srtla-capture/README.md` ("Bench").

Results of 2026-11-12 (CI run 43253012709, `d999ef2`):

| Sender → receiver | 50 Mbit/s delivered | CPU sender / receiver, 50 Mbit/s 20 s | CPU sender / receiver, 3 Mbit/s 30 s | Peak memory sender / receiver | 12 Mbit/s over 2 × 8 Mbit/s | Dead link: damaged frames | Restored link share 15–25 s after |
|---|---|---|---|---|---|---|---|
| upstream → upstream | 100 % | 1090 / 1280 ms | 200 / 190 ms | 1552 / 1556 kB | 100 % | 0 | 12 % |
| **ours** → upstream | 100 % | 1210 / 1280 ms | 190 / 190 ms | 1800 / 1548 kB | 100 % | 0 | 14 % |
| upstream → **ours** | 100 % | 1210 / 1330 ms | 190 / 200 ms | 1556 / 1736 kB | 100 % | 0 | 11 % |
| irlserver → upstream | 100 % | 2330 / 690 ms | 470 / 160 ms | 8464 / 1544 kB | 100 % | 0 | 47 % |

Reading:
- **On par.** Same delivery and recovery as upstream, which compatibility mode reproduces by
  design. CPU within 11 % (our sender at 50 Mbit/s, the closest to the gate: the first thing to
  look at if it flakes), memory within 0.25 MB.
- **irlserver** costs twice the sender CPU and five times the memory, but halves the receiver's
  CPU and gives a restored link its traffic back four times faster (47 % against 12 %): it does
  not reproduce upstream's slow ramp. That is the bar for M1b, not upstream.
- Neither throughput nor aggregation separates anyone: 50 Mbit/s on clean links and 12 Mbit/s
  over two 8 Mbit/s links are delivered in full by all. Harder cases belong to M1b's bench, on
  recorded traces.

## Transport (M1b)

`labs/srtla-capture/bench-transport.sh` then `bench-transport` (CI job `transport-bench`): what
M1b is judged on, per scenario. Frames lost or damaged and longest gap (frame by frame),
intact video (the bitrate of the frames that arrived with exactly the encoder's bytes),
delivered bitrate (every byte the SRT listener got, for information), encoder-to-server latency
over the intact frames (SRT's 2 s buffer included), restored link share on `link-drop`. Median
of the runs. `--gate <receiver>-<sender>` checks a candidate against the baseline (and a
restored link against an even split). Method in `labs/srtla-capture/README.md` ("Transport bench").

Since 2026-11-23 the gate judges the intact video, not the bytes delivered: those count damaged
frames (on `trace-drive` the baseline delivers 1822 kbit/s, of which 1077 are intact frames,
CI run 45081482940), and an encoder that lowers its bitrate to lose fewer frames delivers fewer
bytes by design. Baseline's intact video on that run: 3022–3042 kbit/s on the scenarios that
lose nothing, `real-ride` 2958, `all-links-drop` 2434, `trace-drive` 1077.

Since M1b step 6 the table has a "Recording delivered" column (our transport only; the
baseline has no recording, "–"): a 6 Mbit/s recording, `100 % in <s> s` after the stream ended
when every run got it whole; the gate is absolute, 100 % on every scenario that recorded. CI run
45352392251: 100 % everywhere, in 2 s (`all-links-drop`) to 138 s (`trace-drive`).

Baseline of 2026-11-17 (CI run 44085568015, `e649d57`, median of 3 runs on the ARM64 runner):

| Scenario | Sender → receiver | Frames lost or damaged | Longest gap | Delivered | Latency p50 / p99 |
|---|---|---|---|---|---|
| link-drop | upstream → upstream | 0 | 0 ms | 3343 kbit/s | 2058 / 2064 ms |
| | ours (compatibility) | 0 | 0 ms | 3343 kbit/s | 2058 / 2064 ms |
| | irlserver → upstream | 0 | 0 ms | 3343 kbit/s | 2060 / 2068 ms |
| burst-loss | upstream → upstream | 0 | 0 ms | 3357 kbit/s | 2058 / 2064 ms |
| | ours | 0 | 0 ms | 3357 kbit/s | 2057 / 2064 ms |
| | irlserver | 0 | 0 ms | 3357 kbit/s | 2062 / 2069 ms |
| varying-bandwidth | upstream → upstream | 0 | 0 ms | 3338 kbit/s | 2059 / 2068 ms |
| | ours | 0 | 0 ms | 3338 kbit/s | 2059 / 2068 ms |
| | irlserver | 0 | 0 ms | 3338 kbit/s | 2065 / 2074 ms |
| all-links-drop | upstream → upstream | 209 | 6897 ms | 2687 kbit/s | 2057 / 2064 ms |
| | ours | 209 | 6897 ms | 2686 kbit/s | 2057 / 2064 ms |
| | irlserver | 210 | 6930 ms | 2683 kbit/s | 2062 / 2069 ms |
| real-ride | upstream → upstream | 52 | 924 ms | 3296 kbit/s | 2110 / 2140 ms |
| | ours | 55 | 594 ms | 3295 kbit/s | 2120 / 2135 ms |
| | irlserver | 108 | 660 ms | 3276 kbit/s | 2118 / 2144 ms |
| trace-city | upstream → upstream | 0 | 0 ms | 3336 kbit/s | 2123 / 2133 ms |
| | ours | 0 | 0 ms | 3337 kbit/s | 2123 / 2133 ms |
| | irlserver | 2 | 33 ms | 3336 kbit/s | 2090 / 2099 ms |
| trace-drive | upstream → upstream | 1768 of ~2700 | 3432 ms | 1808 kbit/s | 2078 / 2146 ms |
| | ours | 1726 | 3927 ms | 1838 kbit/s | 2077 / 2115 ms |
| | irlserver | 1956 | 8844 ms | 1706 kbit/s | 2093 / 2394 ms |

Reading:
- **Emulated impairments no longer separate anyone.** Loss, bursts, a dead link, varying
  capacity: SRT's 2 s buffer hides them for all three (0 frames). A 6 s total outage costs
  everyone the same 7 s: nothing to win there without the recording.
- **`trace-drive` is where M1b is won.** Three recorded LTE uplinks, 5.3 Mbit/s together on
  average for a 3.4 Mbit/s stream, and two thirds of the video is lost, by all three senders.
  Upstream's logic drops the Verizon link after a dip and does not take it back for 40 s while
  it carries 1–3 Mbit/s again, and floods the 0.9 Mbit/s ATT link instead (characterisation
  test `trace_drive`). irlserver does no better.
- **Latency**: 2.06–2.13 s median, SRT's 2 s buffer plus the network. A transport that recovers
  losses itself can shorten that buffer: the p50 / p99 columns say by how much.

## Studio codecs (M2 step 1)

`labs/codecs/bench.sh` (CI job `codec-bench`, x64 and ARM64): what freewheel studio's video costs, before it is
built. Ten seconds of `park_joy` (SVT), a camera moving along trees, 1080p played at 30 pictures a second: a
demanding picture, as from a bike. The input is encoded as a box would: one reference picture, no B-frame, constant
bitrate, a keyframe every 2 s. CPU is per second of video: 1000 ms is one CPU, all the time.

Results of 2026-12-28 (CI run 52285935646, `efb9011`), x64 (AMD EPYC 9V74) / ARM64 (Neoverse N2), one thread:

| Decoding | ffmpeg 6.1, for scale | **In Rust, kept** | C++ library |
|---|---|---|---|
| H.265, 6 Mbit/s | 348 / 383 ms | `rusty_h265` **406 / 534 ms** | `libde265` 1164 / 1098 ms |
| H.265, 12 Mbit/s | 484 / 497 ms | `rusty_h265` **580 / 722 ms** | `libde265` 1430 / 1386 ms |
| H.264, 6 Mbit/s | 203 / 210 ms | `rusty_h264` **176 / 414 ms** | `openh264` 426 / 368 ms |
| H.264, 12 Mbit/s | 298 / 296 ms | `rusty_h264` **263 / 502 ms** | `openh264` 599 / 509 ms |

Every picture of every decoder is ffmpeg's, byte for byte.

| `libx264`, 6 Mbit/s, 4 threads | CPU | Speed | Likeness to the source (SSIM) |
|---|---|---|---|
| `superfast` | 858 / 658 ms | 3.7 / 5.2 × real time | 0.778 |
| **`veryfast`** | 1539 / 1186 ms | 1.7 / 2.2 × real time | 0.802 |
| `faster` | 2897 / 2211 ms | 1.2 / 1.6 × real time | 0.816 |
| `fast` | 3649 / 2962 ms | 0.9 / 1.0 × real time | 0.819 |

| Four layers, one thread | CPU |
|---|---|
| 1080p camera | 6 / 6 ms |
| 720p camera, scaled up (first version, not optimised) | 426 / 333 ms |

| 200 damaged streams each (x64 / ARM64) | Crashes, hangs | Right again after the next keyframe |
|---|---|---|
| `rusty_h265` | 0 | 200 / 200 |
| `libde265` | 0 | 200 / 200 |
| `rusty_h264`, a new decoder at the first keyframe after an error | 0 | 200 / 200 |
| `openh264` | 0 | 185 / 184 |

Reading:
- **CI machines differ**: the run before (52281899880, EPYC 9V45) was 1.3 to 2 times faster on x64. Compare lines of one
  run, not runs. Decoding, `veryfast` and a scaled camera: 1.5 to 2.4 CPUs.
- **Not measured**: a rented VPS, real box or phone streams, sound, sending.
- **Scaling** is worth work in step 3: it costs as much as decoding.
- **Step 3**: the studio's own composition replaces that first version, measured by the same script. CI fails when half
  the pictures take more than 11 ms, a third of the time there is (`measure-composition --gate`).
