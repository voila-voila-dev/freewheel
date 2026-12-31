import { Effect } from "effect";
import { ServerUnavailable } from "#telemetry/errors/server-unavailable.ts";
import { TelemetryOutbox } from "#telemetry/services/telemetry-outbox.ts";
import { TelemetryServer } from "#telemetry/services/telemetry-server.ts";
import { receiptOf } from "#telemetry/value-objects/points-delivery.ts";

/**
 * Sends every point of the outbox, the oldest first, and lets each go only once the server has it on its disk.
 * Cut anywhere, it is simply run again. Gives how many points left.
 */
export const deliverPoints = Effect.fnUntraced(function* () {
	const outbox = yield* TelemetryOutbox;
	const server = yield* TelemetryServer;
	let delivered = 0;
	for (;;) {
		const delivery = yield* outbox.nextDelivery;
		if (delivery === null) {
			return delivered;
		}
		const receipt = yield* server
			.deliver(delivery)
			.pipe(
				Effect.tapErrorTag("NumbersTaken", () =>
					outbox.rename.pipe(
						Effect.andThen(
							Effect.logWarning(
								"the server has other points under these numbers: sent again under a new name",
							),
						),
					),
				),
			);
		const expected = receiptOf(delivery);
		if (
			receipt.outbox !== expected.outbox ||
			receipt.acknowledgedSeq !== expected.acknowledgedSeq
		) {
			return yield* new ServerUnavailable({
				reason: "its receipt is for something else",
			});
		}
		yield* outbox.acknowledge(receipt);
		delivered += delivery.entries.length;
	}
});
