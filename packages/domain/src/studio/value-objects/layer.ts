import { Schema } from "effect";
import { SceneId } from "#studio/value-objects/scene-id.ts";

const MOST_PIXELS = 16_384;
const LARGEST_LETTERS = 1024;
const LONGEST_TEXT_BYTES = 4096;
const LOUDEST = 4;

const between = (minimum: number, maximum: number) =>
	Schema.Number.check(Schema.isBetween({ minimum, maximum }));

/** `#rrggbb`. */
const Color = Schema.String.check(Schema.isPattern(/^#[0-9a-fA-F]{6}$/));

/** The name of a file in the studio's media folder, never a path. */
export const MediaFile = Schema.String.check(
	Schema.isPattern(/^(?!\.)[^/\\\u0000-\u001f\u007f-\u009f]+$/),
);

/** 0 silent, 1 as it comes, 4 at most (about +12 dB). */
export const Volume = between(0, LOUDEST);

const lettering = {
	size: between(1, LARGEST_LETTERS),
	color: Color,
};

/** What a layer shows. */
export const Source = Schema.Union([
	Schema.Struct({ kind: Schema.Literal("camera") }),
	Schema.Struct({ kind: Schema.Literal("picture"), file: MediaFile }),
	Schema.Struct({ kind: Schema.Literal("video"), file: MediaFile }),
	Schema.Struct({
		kind: Schema.Literal("text"),
		text: Schema.String.check(
			Schema.makeFilter(
				(text) =>
					new TextEncoder().encode(text).length <= LONGEST_TEXT_BYTES ||
					"is too long",
			),
		),
		...lettering,
	}),
	Schema.Struct({
		kind: Schema.Literal("info"),
		info: Schema.Literals(["time", "distance", "speed"]),
		...lettering,
	}),
	Schema.Struct({ kind: Schema.Literal("color"), color: Color }),
	Schema.Struct({ kind: Schema.Literal("scene"), scene: SceneId }),
]);

export type Source = typeof Source.Type;

const Offset = between(-MOST_PIXELS, MOST_PIXELS);
const Length = between(1, MOST_PIXELS);
const Cut = between(0, MOST_PIXELS);

/** Where a layer goes, in the canvas's pixels; the crop is in the source's. */
export const Placement = Schema.Struct({
	x: Offset,
	y: Offset,
	width: Length,
	height: Length,
	rotationDegrees: between(-360, 360),
	crop: Schema.Struct({ left: Cut, top: Cut, right: Cut, bottom: Cut }),
});

export type Placement = typeof Placement.Type;

/** Something to show, somewhere, more or less see-through, more or less loud. */
export const Layer = Schema.Struct({
	name: Schema.String,
	source: Source,
	placement: Placement,
	visible: Schema.Boolean,
	opacity: between(0, 1),
	volume: Volume,
});

export type Layer = typeof Layer.Type;
