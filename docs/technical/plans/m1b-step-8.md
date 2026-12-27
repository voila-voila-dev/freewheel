# Plan: M1b step 8, Multipath QUIC on the same bench

**Done, 2026-12-27.** Results in `protocol/freewheel.md`, "Multipath QUIC, measured" (CI run
47694752478). Left unmeasured: CPU per datagram, build time, first packets lost on a link other
than link 1, the recording pass (step 7, only if Emilien asks).

Handoff for the agent taking step 8 of `roadmap.md` (M1b, "Multipath QUIC"). Written 2026-11-25
at the end of step 7. Read this whole page, then `roadmap.md` (M1b), `protocol/freewheel.md`
("Goals", "Alternative to evaluate", "How we decide"), `research/01-state-of-the-art.md`
(Multipath QUIC, recommendation 9), `research/02-transport-mechanisms.md` (§12) and the
2026-11-2x entries of `decisions.md` before touching code.

## Goal

**Look at what Multipath QUIC with datagrams gives on our bench, next to our transport. That is
all.** This step measures; it does not decide anything about our protocol. Replacing our
transport is not on the table (Emilien, 2026-12-06): no switch rule, no verdict that moves the
box or the server to QUIC. What to do with the numbers, if anything, is Emilien's call, later
and separately.

The QUIC code lives on its branch and in the lab only.

## State at handoff

- Step 7 is done and merged: `main` at `577975c`, CI run 45492621563 green, our transport
  encrypted beats the baseline on every scenario. Work on branch `m1b-step-8` (from `main`;
  this plan is its first commit).
- The bench is ready: `labs/srtla-capture/bench-transport.sh` takes pairs
  `<receiver>/<sender>`, `bench-transport --gate <receiver>-<sender>` judges one against the
  baseline, CI job `transport-bench` runs 3 runs.
- `Cargo.toml`: no third-party crate without a decision; only the step 7 crypto crates so far.

## The crate (to confirm, step 1)

**`noq`** (n0, the team behind iroh): a hard fork of Quinn with the full Multipath QUIC
extension, now RFC 10069 (formerly draft-ietf-quic-multipath-21), plus unreliable datagrams
(RFC 9221). Sans-io core in `noq-proto`, async layer in `noq`. 1.5.0 (2026-11-19), MIT OR
Apache-2.0, MSRV 1.88 (ours 1.94), in production in iroh since v0.96. Quinn itself (0.11.12)
has no multipath release. Other Rust stacks (`quiche`, `s2n-quic`, `tquic`) are looked at
only if `noq` fails step 1; their multipath support is not checked yet.

TLS: QUIC needs TLS 1.3, so `rustls` and a crypto provider (`ring` or `aws-lc-rs`) come with
it. Audits to check and cite, as for `snow`: `rustls` (Cure53, 2020; later reviews if any),
the provider chosen. This is the dependency cost the research warned about; it is measured
(build time, binary size, crate count) and goes into the results.

## What must be true for a fair comparison

Our transport wins today partly on its scheduler (arrival time, a restored link back to an even
split) and partly on the encoder loop (step 5). QUIC gives the first only if it lets us choose,
and the second not at all. So the candidate is **QUIC plus our brain, as far as its API lets
us**:

1. **Live video as QUIC datagrams**, one SRT packet per datagram, never retransmitted by QUIC
   (SRT resends, as with ours).
2. **Paths**: one QUIC path per modem, each bound to its modem's source address (the lab routes
   by source, `lib/topology.sh`). A path that dies is abandoned and reopened when the link
   returns, as noq allows.
3. **Scheduling**: if noq lets the application pick the path of each datagram, our
   arrival-time scheduler picks it from noq's per-path RTT and congestion window. If it does
   not, noq's own scheduler, and that is a finding in itself (we would have to fork or patch).
4. **Encoder loop**: the sender builds the same `bitrate_control::CapacityReport` from noq's
   per-path stats and sends it on `FREEWHEEL_CAPACITY_SOCKET`, so `lab-encoder` adapts as it
   does with ours. Without this, QUIC would lose on `trace-drive` for a reason that has nothing
   to do with QUIC.
5. **Security on par with step 7**: the box authenticated by its key (client raw public key,
   RFC 7250, or a self-signed client certificate pinned on the server), the server pinned by
   the box, an authorised list on the server, keys made per lab run. No public CA, no SNI.

## Proposed design

- One new crate, `crates/quic-candidate`, the only one allowed the new dependencies (the
  decision scopes them to it). Binaries `quic-sender` and `quic-receiver`, same command lines as
  `freewheel-sender` and `freewheel-receiver`, same `FREEWHEEL_CAPACITY_SOCKET`; keys as
  `QUIC_*` variables documented in their doc comments and in the lab's README.
- The sender reads SRT packets on its local port and sends them as datagrams; the receiver
  writes each datagram to the SRT listener. One thread per side if noq's sans-io core
  (`noq-proto`) can be driven by our `net-sys` `poll` loop; otherwise a single-threaded Tokio
  runtime, recorded in `decisions.md` as a lab-only exception.
- Lab: `SENDER=quic RECEIVER=quic` in `lib/processes.sh`, a key pair per side per run; the pair
  `quic/quic` in `bench-transport.sh`; `bench-transport --gate quic-quic` in CI, **reporting
  only, never blocking** `main` while the step runs.
- Recording upload: a QUIC stream at the lowest priority, as a second pass
  (`quic/quic+recording`), held to the same "100 % of the recording" rule. Only after the live
  pass is judged (below).

## What we measure

Run on the CI runner (ARM64), 3 runs, next to **our transport encrypted** (step 7, CI
45492621563) and the baseline. Reported side by side, no pass or fail for QUIC:

| Measure |
|---|
| Intact video, frames lost, longest gap, per scenario |
| Latency p50 / p99 |
| Share taken back by a restored link on `link-drop` |
| Start on time with one control packet lost (QUIC Initial, Handshake) |
| CPU per datagram (sender and receiver), binary size, dependency count, build time |

No rule turns these numbers into a switch. They are written down and shown to Emilien.

## Steps

Each step ends with tests, clippy (`-D warnings`), `cargo fmt`, docs, a commit. One lab run
locally before pushing; CI has the last word.

1. **Spike, half a day, no commit to `Cargo.toml` yet.** In a scratch project, check on noq
   1.5.0: which multipath version it speaks (RFC 10069 or a draft), several local addresses on
   one connection (one per modem), datagrams on a chosen path, per-path stats (RTT, congestion
   window, lost, bytes in flight), path abandon and reopen, raw public keys or pinned client
   certificates through rustls, and whether `noq-proto` runs without Tokio. Then the audits of
   `noq`/Quinn, `rustls` and the provider. **Back to Emilien with what holds and what does not
   before step 2**: if datagrams cannot be put on a chosen path, or several local addresses are
   not possible, the comparison changes shape.
2. `decisions.md`: the crates, versions, audits, scoped to `quic-candidate`.
3. `quic-candidate`: both binaries, settings types with tests, a localhost test (two paths, one
   cut, the stream goes on), the capacity report from noq's stats.
4. Lab: `SENDER=quic RECEIVER=quic`, keys per run, the `quic/quic` pair; one local run of the
   seven bench scenarios.
5. Start on time: the lab drops the first Initial, then the first Handshake answer, on each
   link in turn; no late start.
6. CI: `--gate quic-quic` reporting; 3 runs; numbers into `freewheel.md` ("Alternative to
   evaluate" becomes "Multipath QUIC, measured").
7. The recording pass only if Emilien asks for it after seeing the live numbers.
8. Results in `freewheel.md` and `roadmap.md` (step 8 ✅ with the CI run), as a measurement, not
   a verdict. The QUIC code stays on branch `m1b-step-8` (as step 4's did) and does not merge;
   only the docs with the numbers go into `main`.

## Lessons from steps 5 to 7 (save yourself the time)

- **Run clippy after every test you add**, not only after code.
- **A clean machine for lab runs**: the host is loaded, local runs are indicative, CI decides.
  Delete `.cache/<name>` once its numbers are written down.
- **Read the reports, not only the table**: `LAB_ENCODER_LOG_REPORTS=1`, `<scenario>.marks`,
  the per-second sizes of `sent.1.frames`.
- **Late starts are the first suspect** when a scenario fails at random: step 3's `random-loss`
  was one lost control packet.
- **Conventions**: code and docs in English, one thing per file (`code-style.md`), every
  decision dated in `decisions.md`, chat with Emilien in French.

## Step 1 results (spike, 2026-12-06, read from the noq 1.6.0 sources)

- **Version**: noq is at 1.6.0 (not 1.5.0). Multipath transport parameter `initial_max_path_id`
  = `0x3e`, code comments cite draft-ietf-quic-multipath-21.
- **Several local addresses on one connection**: yes. `Connection::open_path(FourTuple, PathStatus, now)`,
  client side only, one path per modem source address; `close_path` to abandon, then reopen.
- **Datagram on a chosen path: no.** `datagrams().send(data, drop)` has no path argument; there is
  one datagram queue per connection. In `poll_transmit`, noq walks the paths in `PathId` order and
  writes queued datagrams into whichever path can send (validated, congestion window open). The
  only application lever is `PathStatus`: `Backup` paths carry data only when no `Available` path
  can. So our arrival-time scheduler cannot pick the path without patching noq.
- **Per-path stats**: yes. `path_stats(path_id)` gives `rtt`, `cwnd`, `bandwidth_estimate`,
  `congestion_events`, UDP and frame counters; `rtt(path_id)` and `congestion_state(path_id)` too.
  Enough to build the `CapacityReport`.
- **Without Tokio**: yes. `noq-proto` is sans-io and has no Tokio dependency (only `criterion`
  with `async_tokio` for its benches). It can run in our `net-sys` `poll` loop.
- **Key-based auth**: rustls 0.23.48 supports raw public keys (RFC 7250); wiring them through noq's
  crypto config is to check when coding.
- **Dependencies**: `noq-proto` alone pulls ~115 crates in the tree (rustls, ring, tracing, ...).

What this changes: the measurement can be made two ways, (a) noq as it is, its own path order;
(b) noq with a small patch, a datagram queue per path, so our scheduler picks. Emilien chooses.

**Emilien's choice (2026-12-06): (a), noq as it is.** No patch to noq. Our arrival-time scheduler
is not used; the capacity report to the encoder is still built from noq's per-path stats.
