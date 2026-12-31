import { Schema } from "effect";
import { Position } from "#telemetry/value-objects/position.ts";

/** One point as JSON, at most: some thirty times a GPS fix. */
export const MOST_POINT_BYTES = 4096;

export const POSITION_KIND = "position";

const isPosition = Schema.is(Schema.Struct(Position.fields));

/** What a point measures: 1 to 32 lower-case letters, digits and dashes. */
export const PointKind = Schema.String.check(
	Schema.isPattern(/^[a-z0-9-]{1,32}$/),
);

/**
 * Something the box measured at one moment. The server keeps the kinds it does not know as they are, so that a
 * box can be updated before it.
 */
export const TelemetryPoint = Schema.Struct({
	/** Unix time in milliseconds, by the box's clock. */
	atMs: Schema.Int.check(Schema.isGreaterThanOrEqualTo(0)),
	kind: PointKind,
	data: Schema.JsonObject,
}).check(
	Schema.makeFilter(
		(point) =>
			new TextEncoder().encode(JSON.stringify(point)).length <=
				MOST_POINT_BYTES || "is too long",
	),
);

export type TelemetryPoint = typeof TelemetryPoint.Type;

/** A point as the box takes it in: the data of a kind it knows is checked too. */
export const MeasuredPoint = TelemetryPoint.check(
	Schema.makeFilter(
		(point) =>
			point.kind !== POSITION_KIND ||
			isPosition(point.data) ||
			"is not a position",
	),
);
