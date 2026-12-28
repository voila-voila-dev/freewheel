# Plan: M1b step 9, the recordings upload themselves

Handoff for the agent taking step 9 of `roadmap.md` (M1b, "Recording resume across restarts").
Written 2026-12-27 at the end of step 8. Read this whole page, then `protocol/freewheel.md`
("Background payload", "Handshake", "Recording upload") and the 2026-11-2x entries of
`decisions.md` before touching code. Validated by Emilien on 2026-12-27.

## Goal

**In the evening, plug the box in, and that is all** (Emilien, 2026-12-27). Whatever happened
during the day (link lost, box switched off, power cut, server restarted), the box finds the
server again, works out what is missing and sends it. No button, no command, nothing to choose.
And at any time one can see where it stands: "connected, 3 recordings of 5 safe, 12 GB left,
about 2 h".

This is wider than the roadmap's line, which only resumed one file: a box switched off and on
during a day leaves several.

## What happens today (read in the code, `main` at `577975c`)

1. **A restarted box starts from zero.** The session id is random at each start
   (`random_session_id`), and the server's copy is named after it (`<session id>.recording`): a
   second copy begins, the first stays incomplete.
2. **A restarted server can leave a hole for good.** A chunk is acknowledged once queued in memory
   (4 096 chunks, 6 MB), before the disk has it, and a failed disk write is only logged. The box
   counts it delivered and never sends it again.
3. **One file only** (`FREEWHEEL_RECORDING`), and the upload gives up after `DRAIN_S` (1 h).
4. **No network at start means no start**: without a usable address in the list, or if no link
   opens, `freewheel-sender` exits with an error.
5. **Progress shows only in the logs.**

## Principle: the server knows what it has, the box asks

There is one source of truth, **what is on the server's disk**. Each time the box and the server meet
(first start, restart of either, end of an outage), the same exchange happens:

1. Box: "here is recording X".
2. Server: "I have this much of it on disk".
3. Box: sends the rest.

No special case per kind of failure: resuming is the normal path. The box keeps no map of what
was delivered. This replaces the roadmap's "sender's delivered map kept on disk", which could
disagree with the server's.

## Proposed design

### Recordings on the box

- `FREEWHEEL_RECORDINGS_DIR` replaces `FREEWHEEL_RECORDING` (nothing is deployed): every regular
  file in it is a recording, hidden files aside. New files are found while running.
- **Oldest first, one at a time.** The one being recorded is the newest, so it comes last and goes
  up as it grows. An unreadable file is reported and skipped, and tried again later; it never
  blocks the others.
- **Identity**: a random 128-bit id per recording, kept in `<dir>/.upload/` under the file's
  inode and creation time, so renaming a file changes nothing. Another file under the same name is
  a new recording. An id lost or damaged costs a full upload, never a mixed-up copy.
- **Only bytes safe on the box's own disk go up.** After a power cut a file can come back
  shorter than what was read from it. A thread of its own calls `fdatasync` every 500 ms (a slow
  disk then does not read as a recording that ended) and publishes the safe length; the transport thread never waits for the disk. A file that is
  nevertheless shorter than the server's copy is a new recording.
- **Never gives up**: `DRAIN_S` goes. The box never deletes a recording in this step; the status
  says which ones are safe on the server.
- Recordings only grow at their end (step 6's assumption). A format that rewrites its header when it
  closes (plain MP4) does not fit: M4 must record in one that does not (fragmented MP4, MPEG-TS,
  Matroska written as live). Written in `roadmap.md`, M4.

### On the wire

Payloads of the background class only: the packet layer, encryption and the live class do not
change.

| Kind | Name | Direction | Content |
|---|---|---|---|
| `0x01` | Recording chunk (changed) | box → server | recording number (16 bits), offset, bytes |
| `0x02` | Recording open | box → server | number, recording id (128 bits), length if ended |
| `0x03` | Recording state | server → box | number, id, server run id, bytes on disk from the start, then the ranges on disk beyond, complete or not, or refused (disk full, uploads off) |

- The number is the box's short name for a recording within the session, never reused in it: a late
  copy of a chunk cannot land in the next recording. It costs 2 bytes per chunk.
- **State fits one datagram.** Holes are few; if there are more ranges than fit, those left out
  are sent again, which is harmless (a chunk is written at its offset).
- Open is repeated every 500 ms until its State comes. No chunk leaves before.
- **When the box asks**: at each session opening (each welcome, or accept in clear), every 5 s
  during an upload, and at the end until the State says complete.
- **The run id** is random at each server start. The same one: the box keeps its ACKs' knowledge.
  Another one: the server restarted, and the box starts again from the State.
- An ACK keeps its meaning, "received", and drives the sending. Only a State means "on disk",
  and **only a State makes a recording complete**. ACKed bytes still missing from the States 10 s
  later (a failed write) go again.
- The sender must read background payloads coming from the server: today it hands every data payload
  to SRT, whatever its class. Tested first.

### Copies on the server

- One directory per box key, one file per recording:
  `<FREEWHEEL_RECORDING_DIR>/<box public key>/<recording id>.partial`, renamed `.recording` once whole.
  A box reaches only its own. In clear (lab): `plaintext/` instead of the key.
- Beside it, a map of what is on disk. Every second while something was written: `fdatasync` the
  copy, **then** replace the map (temporary file, `fsync`, rename, `fsync` of the directory). A
  crash in between leaves a map that says less than the disk holds, never more.
- A damaged map counts as absent: the recording goes again from the start.
- All of it on the writer thread: the live path never waits for the disk. The transport asks for a
  State without blocking.
- Disk full: the State says so, the box waits and asks again every 30 s; the live stream goes on.

### Always reconnecting

- `freewheel-sender` starts without a network, without an address and without the server, and keeps
  trying (every second, then up to every 10 s). It reads the address list again when it changes, not
  only on `SIGHUP`, and looks the server's name up again after 30 s without an answer.
- It uploads with no live stream running: the evening case.
- Wrong keys or an invalid setting still stop it, with a clear message: retrying cannot fix them.
- Starting the program at boot is the OS image's job (M6), joining the Wi-Fi the agent's (M5). This
  step makes the program ready for both.

### Seeing where it stands

- `FREEWHEEL_UPLOAD_STATUS=<path>`: a small JSON file replaced every second: connection
  (`no_network`, `connecting`, `connected`), upload (`waiting`, `uploading`, `all_safe`,
  `server_disk_full`, `server_refuses`), recordings safe / total, bytes safe / total, rate over the last 30 s, time
  left, and each recording with its share.
- `freewheel-upload-status` prints it as one plain sentence, then one line per recording. A status
  older than 5 s reads "the box's sender is not running".
- "Safe" always means on the server's disk, never only sent.
- The box's screen or LED, and the web pages of M2 and M5, read the same file.

## What must be true at the end

| Check | Expected |
|---|---|
| Copies after any mix of restarts and outages | byte for byte, every recording |
| Recordings shown safe | whole on the server's disk, always |
| Sent twice after a restart of either side | at most what went in the last 2 s, plus what was in flight |
| Upload running again once a link is back | under 5 s |
| Live stream, upload on, against step 7 | same gates (CI 45492621563) |
| Upload off | step 5's datagrams to the bit (`freewheel_recording_off.rs`) |

The bench's `+recording` pass stays at 100 % on every scenario.

## Steps

Each step ends with tests, clippy (`-D warnings`), `cargo fmt`, docs, a commit. One lab run
locally before pushing; CI has the last word.

1. ✅ **Wire**: the three payloads in `bonding-protocol`, with the usual proofs (exact layouts, round
   trips, fuzzing, no allocation).
2. ✅ **Server**: the copy, its map, the writer thread, State. Tests on a fake disk that loses what was
   not synced: a crash between any two operations never leaves a map that says too much.
3. ✅ **Box, one recording**: identity, safe length, Open / State, starting again from a State. Tests on
   the simulated network: box restart, server restart, both, a lost Open, a lost State, a failed
   write.
4. ✅ **Box, the folder**: order, new files, unreadable files, a file replaced under the same name.
5. ✅ **Always reconnecting**: start with no network, links that come and go, the server's address
   changing.
6. ✅ **Status**: the JSON file, the command, the logs.
7. ✅ **Lab**: `box-reboot` (`kill -9`, a new recording at each start), `server-crash` (`kill -9`),
   `evening` (three recordings waiting, no live stream, the server reached late), and one
   scenario that kills either side at random moments, its seed in the marks. The lab's copy finder
   (`recording_copy`, the largest file) moves to the new names.
8. ✅ **CI and docs**: 3 runs, numbers in `freewheel.md`, `roadmap.md` (step 9 ✅), then M1b's "done
   when" checked line by line before calling M1b done.

A real power cut cannot be tested in CI; the fake disk stands in for it. The real test is M3's:
pull the plug on the box.

## Not in this step

- Deleting recordings from the box once they are safe, or old ones from the server.
- The web pages (M2, M5), starting at boot (M6), joining the Wi-Fi (M5).
- The recording calculator and rekeying (already "later" in `roadmap.md`).

## Which links carry the recordings (Emilien, 2026-12-27)

Every link by default, mobile data included; it is just a setting. `FREEWHEEL_RECORDING_LINKS`: the
source addresses allowed to carry recordings, empty for all. The live stream uses every link whatever
it says. For scale: 8 h at the lab's 6 Mbit/s is about 22 GB. Built in step 4.
