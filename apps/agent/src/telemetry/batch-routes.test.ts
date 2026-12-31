import { afterEach, beforeEach, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BunHttpServer } from "@effect/platform-bun";
import { TelemetryOutbox } from "@freewheel/domain/telemetry/services/telemetry-outbox";
import { Effect, Layer, ManagedRuntime } from "effect";
import { HttpRouter } from "effect/http";
import { batchRoutes } from "#telemetry/batch-routes.ts";
import { sqliteOutbox } from "#telemetry/sqlite-outbox.ts";

const makeRuntime = (directory: string) =>
	ManagedRuntime.make(
		HttpRouter.serve(batchRoutes, {
			disableLogger: true,
			disableListenLog: true,
		}).pipe(
			Layer.provide(BunHttpServer.layer({ unix: join(directory, "socket") })),
			Layer.provideMerge(sqliteOutbox(join(directory, "outbox.sqlite"))),
		),
	);

let directory: string;
let runtime: ReturnType<typeof makeRuntime>;
beforeEach(async () => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-agent-"));
	runtime = makeRuntime(directory);
	await runtime.runPromise(Effect.void);
});
afterEach(async () => {
	await runtime.dispose();
	rmSync(directory, { recursive: true });
});

const put = (id: string, points: unknown) =>
	fetch(`http://agent/telemetry/batches/${id}`, {
		method: "PUT",
		body: JSON.stringify({ points }),
		headers: { "content-type": "application/json" },
		unix: join(directory, "socket"),
	});
const waiting = () =>
	runtime.runPromise(
		TelemetryOutbox.pipe(
			Effect.flatMap((outbox) => outbox.nextDelivery),
			Effect.map((delivery) => delivery?.entries.length ?? 0),
		),
	);

const point = {
	atMs: 1,
	kind: "position",
	data: { latitude: 47.9, longitude: -1.6, altitude: 30 },
};

describe("a batch of points given on the box", () => {
	it("is kept, once however often it is given", async () => {
		expect((await put("first-batch", [point, point])).status).toBe(204);
		expect((await put("first-batch", [point, point])).status).toBe(204);
		expect((await put("second-batch", [point])).status).toBe(204);
		expect(await waiting()).toBe(3);
	});

	it.each([
		["short", [point]],
		["first-batch", [point, { ...point, data: { latitude: 100 } }]],
		["first-batch", "points"],
		["first-batch", Array.from({ length: 1001 }, () => point)],
	])("is refused whole when it is wrong (%#)", async (id, points) => {
		expect((await put(id, points)).status).toBe(400);
		expect(await waiting()).toBe(0);
	});
});
