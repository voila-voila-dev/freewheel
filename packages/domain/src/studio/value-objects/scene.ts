import { Schema } from "effect";
import { Id } from "#studio/value-objects/id.ts";
import { Layer, MediaFile, Volume } from "#studio/value-objects/layer.ts";

const SMALLEST_SIDE = 16;
const LARGEST_SIDE = 4096;

/** A width or a height in pixels: even, as video needs. */
export const Side = Schema.Int.check(
	Schema.isBetween({ minimum: SMALLEST_SIDE, maximum: LARGEST_SIDE }),
	Schema.isMultipleOf(2),
);

/** What viewers see and hear at a given moment. */
export const Scene = Schema.Struct({
	id: Id,
	name: Schema.String,
	width: Side,
	height: Side,
	/** From the back to the front. */
	layers: Schema.Array(Layer),
	/** Played over and over while the scene is on air. */
	music: Schema.NullOr(Schema.Struct({ file: MediaFile, volume: Volume })),
});

export type Scene = typeof Scene.Type;
