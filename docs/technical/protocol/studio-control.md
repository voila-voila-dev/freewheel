# Holding the studio

How the control room reaches `freewheel-studio` (M2 step 9). Two parts: the studio's own socket, for the programs of its
machine, and the server's routes, for the owner's phone.

```
phone ═ HTTP, in the tunnel ═▶ freewheel-server ─ Unix socket ─▶ freewheel-studio
                               freewheel-server status ─────────▶
```

**The promise**: whoever looks sees what the studio does, not what was asked; and whoever looks never slows it down.

## The studio's socket

Its path is `control` in the studio's configuration, `null` for none. Its owner and its group may connect (mode 0660).

A message is a kind (1 byte), a length (4 bytes, big-endian) and as many bytes: `j` for JSON, `p` for a preview.

| Said by the studio | When |
|---|---|
| `{"show": <the show file>}` | First |
| `{"state": …, "figures": …}` | Whenever the state changes, and every second |
| `{"answer": 12, "refused": null}` | To whoever asked number 12; `refused` says why when it was not done |
| A preview: the length of its name (1 byte), `outputs/<id>` or `cameras/<id>`, a JPEG | 4 times a second, while somebody watches |

`state` and `figures` are `StudioNews` in `packages/domain`; one file is read by the tests of both sides
(`fixtures/studio-news.json`). A studio that says nothing for 5 s is taken for lost.

| Asked of the studio | |
|---|---|
| `{"number": 12, "ask": <command>}` | Done at once, before the next picture |
| `{"watch": true}` | Previews for the next 3 s |

Commands (`StudioCommand` in `packages/domain`, `Command` in `crates/studio`, one file for both tests,
`fixtures/studio-commands.json`):

| Command | |
|---|---|
| `{"do": "start"}`, `{"do": "stop"}` | The live |
| `{"do": "choose", "output": "stream", "scene": "camera"}` | |
| `{"do": "lock", "output": "stream", "locked": true}` | Cues wait |
| `{"do": "hide", "output": null, "private": true}` | *Private*; `null` for every output |
| `{"do": "mute", "output": null, "muted": true}` | |
| `{"do": "set", "value": "message", "to": "Hello"}` | |
| `{"do": "event", "event": "goal", "said": {"player": "10"}}` | Its cues play |

**Nothing here makes a picture wait.** Each connection has its own threads and at most 64 messages waiting: past that, it is
cut, and may call again. 16 connections at most, 64 KiB per request. Previews are 480 pixels wide and made only while watched:
about 3.5 ms each on an Apple M-series laptop, out of the 33 ms of a picture.

## The server's routes

| Route | |
|---|---|
| `GET /` | The page (`apps/web`) |
| `GET /control/updates` | Server-sent events, a `RoomUpdate` each: everything first, then what changed. A slow page gets the last state, not all of them |
| `POST /control/commands` | A command. 204: the studio did it. 409 and `{"reason": …}`: it refused. 503: it did not answer, so it may be done or not |
| `GET /control/previews/<outputs or cameras>/<id>?after=<n>` | Waits for the first preview after number `n`, given in `x-preview`; 204 when none comes within 2 s |

The page asks for a preview once it has the one before: a slow phone gets fewer of them, never late ones. A page nobody looks at
asks for none.

## Who may hold the live

- **The owner's devices only**, by their address in the tunnel (`FREEWHEEL_OWNER_ADDRESSES`): WireGuard lets a peer send from
  its own only. Any other gets 403, the box included: the server refuses to start if a box is in the list.
- **Only from this page.** A site opened on the same phone could call an address of the tunnel: the server checks the `Host` and
  the `Origin` of each request.
- The position of the rider is never told to the page, only how old the last one is.
- Moderators, over HTTPS, come with step 10.

## Settings of the server

| Variable | Meaning |
|---|---|
| `FREEWHEEL_STUDIO_SOCKET` | The studio's socket. Without it, no control room |
| `FREEWHEEL_OWNER_ADDRESSES` | Addresses in the tunnel, a comma between two |
| `FREEWHEEL_WEB_DIR` | `apps/web`, built |

## Where it stands

`freewheel-server status` asks the studio itself, so its first line is there even with the server stopped:

```
LIVE for 2 h 14 · YouTube ✓ · Twitch ✓ · box: 3.1 Mbit/s
```

The page and the command share their sentences: `packages/at-a-glance`, in English and in French.

## Tests

- `crates/freewheel-studio/tests/control.rs`: the real program through its socket; one who does not listen is cut and holds
  nobody; *Private* survives a crash.
- `apps/server/src/control-room/control-room.test.ts`: strangers and other sites refused, the studio gone and back.
- `apps/web/src/control-room/control-room.test.tsx`: what the page says in each state.
- `labs/control-room` (CI job `control-room`): a real browser of a phone's size, the real server and studio, a camera over SRT and
  two platforms played by ffmpeg. Twenty touches, each on air within 500 ms; the studio, then the server, killed during a live.
