import { Database } from "bun:sqlite";
import { afterEach, beforeEach, describe, expect, it, spyOn } from "bun:test";
import {
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BunHttpServer } from "@effect/platform-bun";
import { Effect, Layer, ManagedRuntime } from "effect";
import { HttpRouter, HttpServer } from "effect/http";
import { readServerStatus } from "#status/server-status.ts";
import { parseBoxAddresses } from "#telemetry/box-addresses.ts";
import { sqliteTelemetryStore } from "#telemetry/sqlite-telemetry-store.ts";
import { telemetryRoutes } from "#telemetry/telemetry-routes.ts";
import { uploadStatusFiles } from "#telemetry/upload-status-files.ts";

const OUTBOX = "0123456789abcdef".repeat(2);
const LATITUDE = 47.123456;

const sample = await Bun.file(
	new URL(
		"../../../../packages/domain/fixtures/upload-status.json",
		import.meta.url,
	),
).json();

let directory: string;
let names: string;
let database: string;
let stop: () => Promise<void>;
let url: string;

const start = async (boxes: string) => {
	const layer = HttpRouter.serve(
		telemetryRoutes(parseBoxAddresses(boxes), uploadStatusFiles(names)),
		{ disableLogger: true, disableListenLog: true },
	).pipe(
		Layer.provide(sqliteTelemetryStore(database)),
		Layer.provideMerge(
			BunHttpServer.layer({
				hostname: "127.0.0.1",
				port: 0,
				maxRequestBodySize: 100_000,
			}),
		),
	);
	const runtime = ManagedRuntime.make(layer);
	url = await runtime.runPromise(
		HttpServer.addressFormattedWith((address) => Effect.succeed(address)),
	);
	stop = () => runtime.dispose();
};

beforeEach(async () => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-server-"));
	names = join(directory, "names");
	database = join(directory, "telemetry.sqlite");
	mkdirSync(names);
	await start("127.0.0.1 plaintext");
});
afterEach(async () => {
	await stop();
	rmSync(directory, { recursive: true });
});

const entry = (seq: number, atMs = seq * 1000) => ({
	seq,
	item: {
		atMs,
		kind: "position",
		data: { latitude: LATITUDE, longitude: -1.6, altitude: null },
	},
});
const entries = (first: number, last: number) =>
	Array.from({ length: last - first + 1 }, (_, index) => entry(first + index));

const post = (body: unknown) =>
	fetch(`${url}/telemetry/points`, {
		method: "POST",
		body: typeof body === "string" ? body : JSON.stringify(body),
		headers: { "content-type": "application/json" },
	});
const put = (body: unknown) =>
	fetch(`${url}/telemetry/status`, {
		method: "PUT",
		body: JSON.stringify(body),
		headers: { "content-type": "application/json" },
	});

const kept = () => {
	const reader = new Database(database, { readonly: true });
	const rows = reader
		.query<{ seq: number }, []>("SELECT seq FROM points ORDER BY outbox, seq")
		.all();
	reader.close();
	return rows.map((row) => row.seq);
};

describe("the server's telemetry", () => {
	it("keeps each point once, however often it comes", async () => {
		const first = await post({ outbox: OUTBOX, entries: entries(1, 3) });
		expect(first.status).toBe(200);
		expect(await first.json()).toEqual({ outbox: OUTBOX, acknowledgedSeq: 3 });
		const again = await post({ outbox: OUTBOX, entries: entries(1, 5) });
		expect(await again.json()).toEqual({ outbox: OUTBOX, acknowledgedSeq: 5 });
		expect(kept()).toEqual([1, 2, 3, 4, 5]);
	});

	it("does not take the points of a new outbox for old ones", async () => {
		await post({ outbox: OUTBOX, entries: entries(1, 2) });
		await post({ outbox: "f".repeat(32), entries: entries(1, 2) });
		expect(kept()).toEqual([1, 2, 1, 2]);
	});

	it("keeps none of a delivery whose numbers are taken by other points", async () => {
		await post({ outbox: OUTBOX, entries: [entry(2)] });
		const response = await post({
			outbox: OUTBOX,
			entries: [entry(1), entry(2, 999_999), entry(3)],
		});
		expect(response.status).toBe(409);
		expect(kept()).toEqual([2]);
	});

	it("keeps a kind of point it does not know", async () => {
		const item = { atMs: 5, kind: "from-the-future", data: { a: [1, null] } };
		const response = await post({
			outbox: OUTBOX,
			entries: [{ seq: 1, item }],
		});
		expect(response.status).toBe(200);
	});

	it.each([
		"",
		"<html>",
		{},
		{ outbox: OUTBOX, entries: [] },
		{ outbox: "../x", entries: entries(1, 1) },
		{ outbox: OUTBOX, entries: [{ ...entry(1), seq: -1 }] },
		{ outbox: OUTBOX, entries: entries(1, 201) },
	])("refuses what it cannot read (%#)", async (body) => {
		expect((await post(body)).status).toBe(400);
		expect(kept()).toEqual([]);
	});

	it("refuses more than it can hold", async () => {
		const response = await post("x".repeat(200_000)).catch(() => null);
		expect(response?.ok ?? false).toBe(false);
	});

	it("answers the boxes only", async () => {
		await stop();
		await start("10.9.0.2 plaintext");
		const body = { outbox: OUTBOX, entries: entries(1, 1) };
		expect((await post(body)).status).toBe(403);
		expect((await put({ upload: null })).status).toBe(403);
		expect(kept()).toEqual([]);
	});

	it("never says a position in its log", async () => {
		const lines: string[] = [];
		const spies = (["log", "info", "warn", "error"] as const).map((name) =>
			spyOn(console, name).mockImplementation((...words) => {
				lines.push(words.join(" "));
			}),
		);
		try {
			const bad = entry(1);
			await post({
				outbox: OUTBOX,
				entries: [{ ...bad, item: { ...bad.item, kind: "NOT A KIND" } }],
			});
			await post({ outbox: OUTBOX, entries: [entry(1)] });
			await post({ outbox: OUTBOX, entries: [entry(1, 7)] });
		} finally {
			for (const spy of spies) spy.mockRestore();
		}
		expect(lines.length).toBeGreaterThan(0);
		expect(lines.join("\n")).not.toContain(String(LATITUDE));
	});

	it("gives the archiver the box's status as it came, more fields included", async () => {
		const upload = { ...sample, added_by_a_newer_box: [1, 2] };
		expect((await put({ upload })).status).toBe(204);
		const file = join(names, "plaintext.json");
		expect(JSON.parse(readFileSync(file, "utf8"))).toEqual(upload);
		expect(readServerStatus(database).boxes[0]?.upload?.safe_recordings).toBe(
			1,
		);
	});

	it("keeps the recordings' names when the box's sender stops", async () => {
		await put({ upload: sample });
		expect((await put({ upload: null })).status).toBe(204);
		expect(readdirSync(names)).toEqual(["plaintext.json"]);
		expect(readServerStatus(database).boxes[0]?.upload).toBeNull();
	});

	it("says when the last position was measured", async () => {
		await post({ outbox: OUTBOX, entries: entries(1, 3) });
		expect(readServerStatus(database).boxes).toMatchObject([
			{ box: "plaintext", lastPositionMs: 3000, upload: null },
		]);
	});

	it("says where all of it stands even once stopped", async () => {
		await post({ outbox: OUTBOX, entries: entries(1, 3) });
		await stop();
		stop = async () => {};
		expect(readServerStatus(database).boxes).toHaveLength(1);
	});
});
