import { afterEach, beforeEach, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BunHttpServer } from "@effect/platform-bun";
import { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import type { RoomUpdate } from "@freewheel/domain/studio/value-objects/room-update";
import { Effect, Layer, ManagedRuntime, Schema } from "effect";
import { HttpRouter } from "effect/http";
import { controlRoomRoutes } from "#control-room/control-room-routes.ts";
import { hostOf } from "#control-room/room-visitors.ts";
import { statusSentences } from "#status/status-sentences.ts";
import { askStudioView } from "#studio/ask-studio-view.ts";
import { socketStudioControl } from "#studio/socket-studio-control.ts";
import { fakeStudio } from "#testing/fake-studio.ts";

const HOME = Schema.decodeUnknownSync(PrivateAddress)("127.0.0.1");
const PHONE = Schema.decodeUnknownSync(PrivateAddress)("10.9.0.3");
const SERVER = { nowMs: 1000, boxes: [], freeBytes: 5e9 };

let directory: string;
let socket: string;
let studio: Awaited<ReturnType<typeof fakeStudio>>;
let stopServer: () => Promise<void>;
let url: string;

/** A port nobody has: the server must know its own address before it listens. */
const freePort = () => {
	const probe = Bun.listen({
		hostname: HOME,
		port: 0,
		socket: { data: () => {} },
	});
	const { port } = probe;
	probe.stop(true);
	return port;
};

const start = async (owner: PrivateAddress = HOME) => {
	const port = freePort();
	const host = hostOf(HOME, port);
	url = `http://${host}`;
	const runtime = ManagedRuntime.make(
		HttpRouter.serve(
			controlRoomRoutes(
				{ owners: new Set([owner]), host },
				directory,
				() => SERVER,
			),
			{ disableLogger: true, disableListenLog: true },
		).pipe(
			Layer.provide(socketStudioControl(socket)),
			Layer.provide(BunHttpServer.layer({ hostname: HOME, port })),
		),
	);
	await runtime.context();
	stopServer = () => runtime.dispose();
};

beforeEach(async () => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-room-"));
	socket = join(directory, "studio.sock");
	writeFileSync(join(directory, "index.html"), "<h1>the page</h1>");
	studio = await fakeStudio(socket);
	await start();
});
afterEach(async () => {
	await stopServer();
	studio.stop();
	rmSync(directory, { recursive: true });
});

/** What a page hears, one update after the other, as long as it listens. */
const listen = async () => {
	const response = await fetch(`${url}/control/updates`);
	const reader = response.body
		?.pipeThrough(new TextDecoderStream())
		.getReader();
	if (reader === undefined) throw new Error("no updates");
	let text = "";
	const next = async (): Promise<RoomUpdate> => {
		for (;;) {
			const end = text.indexOf("\n\n");
			if (end >= 0) {
				const update = JSON.parse(text.slice("data: ".length, end));
				text = text.slice(end + 2);
				return update;
			}
			const { value, done } = await reader.read();
			if (done) throw new Error("the updates ended");
			text += value;
		}
	};
	const until = async (isIt: (update: RoomUpdate) => boolean) => {
		for (;;) {
			const update = await next();
			if (isIt(update)) return update;
		}
	};
	return { until, leave: () => reader.cancel() };
};

const command = (body: unknown, headers: Record<string, string> = {}) =>
	fetch(`${url}/control/commands`, {
		method: "POST",
		body: JSON.stringify(body),
		headers: { "content-type": "application/json", ...headers },
	});

describe("the control room", () => {
	it("tells a page everything, then what changes", async () => {
		const page = await listen();
		const first = await page.until((update) => update.studio != null);
		expect(first.studio).toEqual(studio.news as typeof first.studio & object);
		const { state, figures } = studio.news;
		studio.tell({ state: { ...state, onAir: "stopped" }, figures });
		const changed = await page.until(
			(update) => update.studio?.state.onAir === "stopped",
		);
		expect(Object.keys(changed)).toEqual(["studio"]);
		await page.leave();
	});

	it("says when the studio leaves, and when it is back", async () => {
		const page = await listen();
		await page.until((update) => update.studio != null);
		studio.stop();
		await page.until((update) => update.studio === null);
		expect((await command({ do: "start" })).status).toBe(503);
		studio = await fakeStudio(socket);
		await page.until((update) => update.studio != null);
		expect((await command({ do: "start" })).status).toBe(204);
		await page.leave();
	});

	it("has the studio do what a page asks, and says why it does not", async () => {
		const page = await listen();
		await page.until((update) => update.studio != null);
		const hide = { do: "hide", output: null, private: true };
		expect((await command(hide)).status).toBe(204);
		expect(studio.asked).toEqual([hide]);
		studio.refused = "no output is called x";
		const refused = await command({ do: "mute", output: "x", muted: true });
		expect(refused.status).toBe(409);
		expect(await refused.json()).toEqual({ reason: "no output is called x" });
		expect((await command({ do: "dance" })).status).toBe(400);
		expect(studio.asked).toHaveLength(2);
		await page.leave();
	});

	it("gives each preview once, and has them made only for whoever looks", async () => {
		const page = await listen();
		await page.until((update) => update.studio != null);
		expect(studio.watches).toBe(0);
		const of = (after: string) =>
			fetch(`${url}/control/previews/outputs/stream?after=${after}`);
		const asking = of("0");
		await Bun.sleep(100);
		studio.preview("cameras/wide", [9]);
		studio.preview("outputs/stream", [1, 2, 3]);
		const first = await asking;
		expect(await first.bytes()).toEqual(Uint8Array.from([1, 2, 3]));
		expect(studio.watches).toBe(1);
		const next = of(first.headers.get("x-preview") ?? "");
		await Bun.sleep(100);
		studio.preview("outputs/stream", [4]);
		expect(await (await next).bytes()).toEqual(Uint8Array.from([4]));
		await page.leave();
	});

	it("gives its page, whatever the address in it", async () => {
		const response = await fetch(url);
		expect(await response.text()).toBe("<h1>the page</h1>");
		expect(response.headers.get("content-security-policy")).toContain(
			"frame-ancestors 'none'",
		);
	});

	it("is closed to any other machine", async () => {
		await stopServer();
		await start(PHONE);
		for (const path of ["/", "/control/updates", "/control/previews/outputs/x"])
			expect((await fetch(url + path)).status).toBe(403);
		expect((await command({ do: "stop" })).status).toBe(403);
		expect(studio.asked).toEqual([]);
	});

	it("is closed to other sites opened on the owner's phone", async () => {
		const elsewhere = { origin: "http://elsewhere.example" };
		expect((await command({ do: "stop" }, elsewhere)).status).toBe(403);
		const renamed = { host: "elsewhere.example" };
		expect((await command({ do: "stop" }, renamed)).status).toBe(403);
		expect((await command({ do: "stop" }, { origin: url })).status).toBe(204);
	});

	it("gives the status command the live's line", async () => {
		const view = await Effect.runPromise(askStudioView(socket));
		expect(statusSentences(SERVER, view)).toStartWith("LIVE for 2 h 14 · ");
		const gone = await Effect.runPromise(askStudioView(`${socket}-none`));
		expect(statusSentences(SERVER, gone)).toStartWith(
			"The studio does not answer\n",
		);
	});
});
