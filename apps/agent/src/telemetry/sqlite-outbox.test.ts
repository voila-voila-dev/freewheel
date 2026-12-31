import { afterEach, beforeEach, describe, expect, it } from "bun:test";
import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Outbox } from "@freewheel/domain/telemetry/aggregates/outbox";
import { TelemetryOutbox } from "@freewheel/domain/telemetry/services/telemetry-outbox";
import { MOST_POINTS_PER_DELIVERY } from "@freewheel/domain/telemetry/value-objects/points-delivery";
import type { TelemetryPoint } from "@freewheel/domain/telemetry/value-objects/telemetry-point";
import { Effect } from "effect";
import { sqliteOutbox } from "#telemetry/sqlite-outbox.ts";

let directory: string;
let path: string;
beforeEach(() => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-outbox-"));
	path = join(directory, "outbox.sqlite");
});
afterEach(() => rmSync(directory, { recursive: true }));

const point = (atMs: number): TelemetryPoint => ({
	atMs,
	kind: "position",
	data: { latitude: 47.9, longitude: -1.6, altitude: null },
});

/** Opens the outbox, uses it and closes it, as one life of the agent. */
const oneLife = <A>(
	use: (outbox: TelemetryOutbox["Service"]) => Effect.Effect<A, unknown>,
): Promise<A> =>
	TelemetryOutbox.pipe(
		Effect.flatMap(use),
		Effect.provide(sqliteOutbox(path)),
		Effect.runPromise,
	);

/** Numbers from 0 to 1, always the same (mulberry32). */
const drawer = (seed: number) => {
	let state = seed;
	return () => {
		state = (state + 0x6d2b79f5) | 0;
		let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
		mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
		return ((mixed ^ (mixed >>> 14)) >>> 0) / 2 ** 32;
	};
};

describe("sqliteOutbox", () => {
	it("behaves as the pure outbox, closed and opened at any moment", async () => {
		const draw = drawer(8);
		let model = Outbox.empty<TelemetryPoint>();
		let measured = 0;
		for (let life = 0; life < 30; life++) {
			await oneLife((outbox) =>
				Effect.gen(function* () {
					for (let step = 0; step < 12; step++) {
						if (draw() < 0.6) {
							const points = Array.from(
								{ length: Math.floor(draw() * 80) },
								() => point(measured++),
							);
							yield* outbox.keep(`batch-${life}-${step}`, points);
							model = points.reduce(Outbox.enqueue, model);
						} else {
							const expected = Outbox.batch(model, MOST_POINTS_PER_DELIVERY);
							const delivery = yield* outbox.nextDelivery;
							expect(
								delivery?.entries.map((entry) => entry.item) ?? [],
							).toEqual(expected.map((entry) => entry.item));
							const last = delivery?.entries.at(-1)?.seq;
							if (delivery && last !== undefined && draw() < 0.7) {
								yield* outbox.acknowledge({
									outbox: delivery.outbox,
									acknowledgedSeq: last,
								});
								model = Outbox.acknowledge(model, expected.at(-1)?.seq ?? -1);
							}
						}
					}
				}),
			);
		}
		expect(measured).toBeGreaterThan(5000);
	});

	it("never gives a number again, even once every point has left", async () => {
		const numbers: number[] = [];
		for (let life = 0; life < 3; life++) {
			await oneLife((outbox) =>
				Effect.gen(function* () {
					yield* outbox.keep(`batch-${life}`, [point(life)]);
					const delivery = yield* outbox.nextDelivery;
					const seq = delivery?.entries[0].seq ?? -1;
					numbers.push(seq);
					yield* outbox.acknowledge({
						outbox: delivery?.outbox as never,
						acknowledgedSeq: seq,
					});
				}),
			);
		}
		expect(numbers).toEqual([1, 2, 3]);
	});

	it("keeps a batch given again once", async () => {
		await oneLife((outbox) => outbox.keep("same-batch", [point(1), point(2)]));
		const delivery = await oneLife((outbox) =>
			outbox
				.keep("same-batch", [point(1), point(2)])
				.pipe(Effect.andThen(outbox.nextDelivery)),
		);
		expect(delivery?.entries).toHaveLength(2);
	});

	it("keeps its name, until told to take another", async () => {
		const name = (outbox: TelemetryOutbox["Service"]) =>
			outbox.nextDelivery.pipe(Effect.map((delivery) => delivery?.outbox));
		await oneLife((outbox) => outbox.keep("one-batch", [point(1)]));
		const first = await oneLife(name);
		expect(await oneLife(name)).toBe(first);
		await oneLife((outbox) => outbox.rename);
		const second = await oneLife(name);
		expect(second).toMatch(/^[0-9a-f]{32}$/);
		expect(second).not.toBe(first);
	});

	it("does not let go of points on a receipt for its former name", async () => {
		const left = await oneLife((outbox) =>
			Effect.gen(function* () {
				yield* outbox.keep("one-batch", [point(1)]);
				const delivery = yield* outbox.nextDelivery;
				yield* outbox.rename;
				yield* outbox.acknowledge({
					outbox: delivery?.outbox as never,
					acknowledgedSeq: 1,
				});
				return yield* outbox.nextDelivery;
			}),
		);
		expect(left?.entries).toHaveLength(1);
	});

	it("sets a damaged database aside and goes on", async () => {
		writeFileSync(
			path,
			"this is not a database, but it is long enough to be one".repeat(100),
		);
		const delivery = await oneLife((outbox) =>
			outbox
				.keep("one-batch", [point(1)])
				.pipe(Effect.andThen(outbox.nextDelivery)),
		);
		expect(delivery?.entries).toHaveLength(1);
		expect(
			readdirSync(directory).filter((name) => name.includes(".damaged-")),
		).toHaveLength(1);
	});
});
