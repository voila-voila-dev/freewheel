import { Schema } from "effect";
import { OutboxId } from "#telemetry/value-objects/outbox-id.ts";
import { TelemetryPoint } from "#telemetry/value-objects/telemetry-point.ts";

/** Points of one delivery, at most: 200 s of GPS, some 20 kB, so that little is sent again after a cut. */
export const MOST_POINTS_PER_DELIVERY = 200;

export const SequenceNumber = Schema.Int.check(
	Schema.isGreaterThanOrEqualTo(0),
);

/** The oldest points of an outbox, on their way to the server. */
export const PointsDelivery = Schema.Struct({
	outbox: OutboxId,
	/** By sequence number, ascending. */
	entries: Schema.NonEmptyArray(
		Schema.Struct({ seq: SequenceNumber, item: TelemetryPoint }),
	).check(Schema.isMaxLength(MOST_POINTS_PER_DELIVERY)),
});

export type PointsDelivery = typeof PointsDelivery.Type;

/** The server's answer: every point of `outbox` up to `acknowledgedSeq` is on its disk. */
export const DeliveryReceipt = Schema.Struct({
	outbox: OutboxId,
	acknowledgedSeq: SequenceNumber,
});

export type DeliveryReceipt = typeof DeliveryReceipt.Type;

/** The only receipt a delivery may get. Anything else must delete nothing on the box. */
export const receiptOf = (delivery: PointsDelivery): DeliveryReceipt => ({
	outbox: delivery.outbox,
	acknowledgedSeq: Math.max(...delivery.entries.map((entry) => entry.seq)),
});
