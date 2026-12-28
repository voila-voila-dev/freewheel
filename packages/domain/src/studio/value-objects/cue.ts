import { Schema } from "effect";
import { Id } from "#studio/value-objects/id.ts";
import { between, MediaFile, Volume } from "#studio/value-objects/layer.ts";
import { HeldValue, ValueNumber } from "#studio/value-objects/value.ts";

const SHORTEST_SECONDS = 0.1;
const LONGEST_SECONDS = 86_400;
const HIGHEST_PRIORITY = 100;

export const Seconds = between(SHORTEST_SECONDS, LONGEST_SECONDS);

/** Something that can happen, and what must be said with it. */
export const EventKind = Schema.Struct({
	id: Id,
	/** The button's text. */
	name: Schema.String,
	details: Schema.Array(
		/** The value it replaces for its cues, and the list it must be an entry of. */
		Schema.Struct({ value: Id, list: Schema.NullOr(Id) }),
	),
});

export type EventKind = typeof EventKind.Type;

/** A value an event changes for good. */
export const Change = Schema.Union([
	Schema.Struct({
		kind: Schema.Literal("add"),
		value: Id,
		number: ValueNumber,
	}),
	Schema.Struct({ kind: Schema.Literal("set"), value: Id, to: HeldValue }),
	/** Keeps what the event says, which otherwise holds only while the cue lasts. */
	Schema.Struct({ kind: Schema.Literal("keep"), value: Id }),
]);

export type Change = typeof Change.Type;

/** What an event sets off: values changed at once, then a scene or a sound for a while. */
export const Cue = Schema.Struct({
	id: Id,
	name: Schema.String,
	event: Id,
	/** The highest goes first, then the oldest. */
	priority: Schema.Int.check(
		Schema.isBetween({ minimum: 0, maximum: HIGHEST_PRIORITY }),
	),
	lastsSeconds: Seconds,
	/** An output it has waited for longer than this does without it. */
	tooLateAfterSeconds: Seconds,
	changes: Schema.Array(Change),
	views: Schema.Array(
		Schema.Struct({
			output: Id,
			/** `null` leaves the scene on air. */
			scene: Schema.NullOr(Id),
			sound: Schema.NullOr(
				Schema.Struct({
					/** A value that can name the file. */
					value: Schema.NullOr(Id),
					/** The file when no value names one. */
					file: Schema.NullOr(MediaFile),
					volume: Volume,
				}),
			),
		}),
	),
});

export type Cue = typeof Cue.Type;
