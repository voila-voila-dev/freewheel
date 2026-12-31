# Telemetry

What the box measures (its position first) and where its uploads stand, kept on the box until the server has it on its
disk (M2 step 8). JSON over HTTP, inside the tunnel. The schemas are in `packages/domain/src/telemetry/`, the box's part in
`apps/agent`, the server's in `apps/server`.

```
programs of the box ─ Unix socket ─▶ freewheel-agent ═ HTTP, in the tunnel ═▶ freewheel-server ─▶ telemetry.sqlite
freewheel-sender ── status file ───▶      │                                        └─▶ <box public key>.json ─▶ freewheel-archiver
                                     outbox.sqlite
```

**The promise**: a point the agent said it keeps reaches the server's disk, once, whatever is cut or killed on the way.

## A point

`{"atMs": 1800000000000, "kind": "position", "data": {"latitude": 47.9, "longitude": -1.6, "altitude": 32}}`

- `atMs`: Unix milliseconds by the box's clock. `kind`: 1 to 32 lower-case letters, digits and dashes. `data`: a JSON object.
  4096 bytes in all, at most.
- The box checks the data of the kinds it knows (`position` so far). The server keeps a kind it does not know as it is, so
  that a box may be updated before it.

## Giving points to the agent

`PUT /telemetry/batches/<id>` on the Unix socket, `{"points": […]}`, 1000 at most. The id is the sender's choice, new for
each batch (a UUID).

| Answer | Meaning |
|---|---|
| 204 | They are on the box's disk |
| 400 | One of them is wrong: none is kept |
| 503 | The disk refused: none is kept |

Without a 204, give the same batch again under the same id: it counts once (the last 1000 ids are remembered).

## From the box to the server

`POST /telemetry/points`, `{"outbox": "<32 hex digits>", "entries": [{"seq": 12, "item": <point>}, …]}`: the oldest points, 200
at most, every 5 s and until none is left. The answer is the receipt, `{"outbox": …, "acknowledgedSeq": 211}`, once all of them
are on the server's disk. Only that very receipt lets them go from the box.

- **A point is known by its box, its outbox and its number.** Sent twice, it is kept once.
- **The outbox has a name of its own**, drawn with the box's database. A box whose disk is replaced numbers from the start
  again: by the box and the number alone, its new points would be taken for old ones, and lost.
- **Other points under the same numbers** (the box's disk was put back as it was): 409, nothing is kept, and the box sends all it
  has again under a new name.
- Both databases commit with `synchronous = FULL`, and the box never gives a number twice.
- A box's database found damaged is set aside (`outbox.sqlite.damaged-…`) and a new one starts. The server's stops the server
  instead: the boxes keep their points meanwhile.

`PUT /telemetry/status`, `{"upload": <status> | null}`: what `freewheel-sender` writes in `FREEWHEEL_UPLOAD_STATUS`, as it is
([freewheel.md](freewheel.md), "Where the upload stands"), `null` when it is not running. Looked at every 10 s, sent when it
changed and every 30 s anyway. The server writes it to `<box public key>.json` for `freewheel-archiver`, which finds the
recordings' real names there.

## Who may send

WireGuard lets a peer send from its own address only: the address is the proof. `FREEWHEEL_BOXES` says which box is behind
each, one per line, `<address> <box public key>`, `#` for comments. Any other address gets 403. Both programs refuse an address
that is not a private one: the points go in clear inside the tunnel. Neither writes a position in its log, and their files are
closed to other users.

## Settings

| Program | Variable | Meaning |
|---|---|---|
| agent | `FREEWHEEL_SERVER_URL` | `http://<address in the tunnel>:7000` |
| agent | `FREEWHEEL_AGENT_DIR` | Where `outbox.sqlite` is |
| agent | `FREEWHEEL_AGENT_SOCKET` | The Unix socket |
| agent | `FREEWHEEL_UPLOAD_STATUS` | The file `freewheel-sender` writes |
| agent | `FREEWHEEL_POINTS_PERIOD_S`, `FREEWHEEL_STATUS_PERIOD_S` | 5 and 10 |
| server | `FREEWHEEL_SERVER_ADDRESS`, `FREEWHEEL_SERVER_PORT` | Its address in the tunnel, 7000 |
| server | `FREEWHEEL_SERVER_DIR` | Where `telemetry.sqlite` is |
| server | `FREEWHEEL_BOXES` | The boxes' addresses, read once, at start |
| server | `FREEWHEEL_ARCHIVE_NAMES_DIR` | Where the archiver reads the names |

## Where it stands

`freewheel-server status`, on the server, reads the database (even with the server stopped). A first line about the live comes
from the studio ([studio-control.md](studio-control.md)), when the server has one:

```
Box 3f2a9c01b: last news 4 s ago
  Recordings: 3 of 5 safe, 12 GB left, about 2 h 05
  Last position: 6 s ago
Server: 61 GB free
```

## Tests

- `packages/domain/src/telemetry/use-cases/deliver-points.test.ts`: nothing leaves without the right receipt.
- `apps/agent/src/telemetry/sqlite-outbox.test.ts`: the database behaves as the pure `Outbox`, closed and opened at any moment.
- `apps/server/src/telemetry/telemetry-server.test.ts`: once each, strangers and nonsense refused, no position in the log.
- `labs/telemetry/run.sh` (CI job `telemetry`): the real programs. Three hours offline then a poor network; cuts; both killed at
  random; either disk full; the box's disk replaced, or put back as it was.

Not here yet: what reads the GPS and the other sensors (M5). Until then only the labs give points.
