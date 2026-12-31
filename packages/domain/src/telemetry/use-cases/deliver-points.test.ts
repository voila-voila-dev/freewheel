import { describe, expect, it } from "bun:test";
import { Effect, Schema } from "effect";
import { Outbox } from "#telemetry/aggregates/outbox.ts";
import { NumbersTaken } from "#telemetry/errors/numbers-taken.ts";
import { ServerUnavailable } from "#telemetry/errors/server-unavailable.ts";
import { TelemetryOutbox } from "#telemetry/services/telemetry-outbox.ts";
import { TelemetryServer } from "#telemetry/services/telemetry-server.ts";
import { deliverPoints } from "#telemetry/use-cases/deliver-points.ts";
import { OutboxId } from "#telemetry/value-objects/outbox-id.ts";
import {
	type DeliveryReceipt,
	PointsDelivery,
	receiptOf,
} from "#telemetry/value-objects/points-delivery.ts";
import type { TelemetryPoint } from "#telemetry/value-objects/telemetry-point.ts";

const point = (atMs: number): TelemetryPoint => ({
	atMs,
	kind: "power",
	data: {},
});
const outboxName = (letter: string) =>
	Schema.decodeUnknownSync(OutboxId)(letter.repeat(32));

/** An outbox in memory: the pure model behind the port. */
const memoryOutbox = (points: number, deliverySize = 2) => {
	let name = outboxName("a");
	let model = Array.from({ length: points }, (_, index) => point(index)).reduce(
		Outbox.enqueue,
		Outbox.empty<TelemetryPoint>(),
	);
	return {
		pending: () => model.pending.length,
		service: {
			keep: () => Effect.void,
			nextDelivery: Effect.sync(() => {
				const entries = Outbox.batch(model, deliverySize);
				return entries.length === 0
					? null
					: Schema.decodeUnknownSync(PointsDelivery)({ outbox: name, entries });
			}),
			acknowledge: (receipt: DeliveryReceipt) =>
				Effect.sync(() => {
					model = Outbox.acknowledge(model, receipt.acknowledgedSeq);
				}),
			rename: Effect.sync(() => {
				name = outboxName("b");
			}),
		},
	};
};

const deliver = (
	outbox: TelemetryOutbox["Service"],
	server: TelemetryServer["Service"]["deliver"],
) =>
	deliverPoints().pipe(
		Effect.provideService(TelemetryOutbox, outbox),
		Effect.provideService(TelemetryServer, {
			deliver: server,
			report: () => Effect.void,
		}),
		Effect.result,
		Effect.runPromise,
	);

describe("deliverPoints", () => {
	it("empties the outbox, one delivery after the other", async () => {
		const outbox = memoryOutbox(5);
		const got: number[] = [];
		const result = await deliver(outbox.service, (delivery) => {
			got.push(...delivery.entries.map((entry) => entry.item.atMs));
			return Effect.succeed(receiptOf(delivery));
		});
		expect(result).toMatchObject({ _tag: "Success", success: 5 });
		expect(got).toEqual([0, 1, 2, 3, 4]);
		expect(outbox.pending()).toBe(0);
	});

	it("lets nothing go without the server's word", async () => {
		const outbox = memoryOutbox(5);
		await deliver(outbox.service, () =>
			Effect.fail(new ServerUnavailable({ reason: "no answer" })),
		);
		expect(outbox.pending()).toBe(5);
	});

	it.each([
		{ outbox: outboxName("a"), acknowledgedSeq: 1_000_000 },
		{ outbox: outboxName("a"), acknowledgedSeq: 0 },
		{ outbox: outboxName("c"), acknowledgedSeq: 1 },
	])("lets nothing go on the wrong receipt %p", async (receipt) => {
		const outbox = memoryOutbox(5);
		const result = await deliver(outbox.service, () => Effect.succeed(receipt));
		expect(result._tag).toBe("Failure");
		expect(outbox.pending()).toBe(5);
	});

	it("sends all of it again under a new name when its numbers are taken", async () => {
		const outbox = memoryOutbox(3);
		const names: string[] = [];
		const server: TelemetryServer["Service"]["deliver"] = (delivery) => {
			names.push(delivery.outbox[0] ?? "");
			return delivery.outbox === outboxName("a")
				? Effect.fail(new NumbersTaken())
				: Effect.succeed(receiptOf(delivery));
		};
		expect((await deliver(outbox.service, server))._tag).toBe("Failure");
		expect(outbox.pending()).toBe(3);
		expect((await deliver(outbox.service, server))._tag).toBe("Success");
		expect(names).toEqual(["a", "b", "b"]);
	});
});
