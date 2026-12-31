import { Schema } from "effect";

const degrees = (most: number) =>
	Schema.Number.check(Schema.isBetween({ minimum: -most, maximum: most }));

/** A GPS fix as the box records it: the data of a telemetry point of the kind `position`. */
export class Position extends Schema.Class<Position>("Position")({
	latitude: degrees(90),
	longitude: degrees(180),
	/** Metres above sea level; null when the fix has no altitude. */
	altitude: Schema.NullOr(Schema.Finite),
}) {}
