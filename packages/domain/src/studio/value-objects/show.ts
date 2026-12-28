import { Schema } from "effect";
import { Cue, EventKind, Seconds } from "#studio/value-objects/cue.ts";
import { Id } from "#studio/value-objects/id.ts";
import { Volume } from "#studio/value-objects/layer.ts";
import { Scene, Side } from "#studio/value-objects/scene.ts";
import { HeldValue, ValueSlot } from "#studio/value-objects/value.ts";

const MOST_OUTPUTS = 16;

export const Camera = Schema.Struct({
	id: Id,
	name: Schema.String,
	/** Its ways in, the preferred one first. */
	inputs: Schema.NonEmptyArray(Id),
});

export type Camera = typeof Camera.Type;

/** Things an event can name, each with what the values become then. */
export const List = Schema.Struct({
	id: Id,
	name: Schema.String,
	entries: Schema.Array(
		Schema.Struct({
			id: Id,
			name: Schema.String,
			values: Schema.Record(Id, HeldValue),
		}),
	),
});

export type List = typeof List.Type;

/** One picture and its sound going somewhere. */
export const Output = Schema.Struct({
	id: Id,
	name: Schema.String,
	width: Side,
	height: Side,
	/** 0 for an output without sound. */
	volume: Volume,
	scenes: Schema.Union([
		Schema.Struct({
			kind: Schema.Literal("own"),
			/** The scene a live begins with. */
			first: Id,
			/** Shown by itself while a camera the scene needs is away. */
			waiting: Id,
			/** Shows and plays nothing of any camera. */
			private: Id,
		}),
		Schema.Struct({ kind: Schema.Literal("sameAs"), output: Id }),
	]),
});

export type Output = typeof Output.Type;

/**
 * A show file, field by field: all that makes one kind of live. The studio itself (`crates/studio`) has
 * the last word: it also checks how the parts refer to one another.
 */
export const Show = Schema.Struct({
	version: Schema.Literal(1),
	picturesPerSecond: Schema.Literals([25, 30, 50, 60]),
	live: Schema.Struct({
		startsWithACamera: Schema.Boolean,
		/** `null`: only a person ends it. */
		endsAfterSecondsWithoutCamera: Schema.NullOr(Seconds),
	}),
	cameras: Schema.Array(Camera),
	values: Schema.Array(ValueSlot),
	lists: Schema.Array(List),
	scenes: Schema.Array(Scene),
	outputs: Schema.NonEmptyArray(Output).check(Schema.isMaxLength(MOST_OUTPUTS)),
	events: Schema.Array(EventKind),
	cues: Schema.Array(Cue),
});

export type Show = typeof Show.Type;
