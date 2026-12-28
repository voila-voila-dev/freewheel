import { Schema } from "effect";
import { Id } from "#studio/value-objects/id.ts";
import { between, MediaFile, ShortText } from "#studio/value-objects/layer.ts";

const MOST_NUMBER = 1e12;

export const ValueNumber = between(-MOST_NUMBER, MOST_NUMBER);

const slot = { id: Id, name: Schema.String };

/** A named value, given from outside and shown by layers; `start` is what it holds at first. */
export const ValueSlot = Schema.Union([
	Schema.Struct({ ...slot, kind: Schema.Literal("text"), start: ShortText }),
	Schema.Struct({
		...slot,
		kind: Schema.Literal("number"),
		start: ValueNumber,
	}),
	Schema.Struct({
		...slot,
		kind: Schema.Literal("file"),
		start: Schema.NullOr(MediaFile),
	}),
]);

export type ValueSlot = typeof ValueSlot.Type;

/** What a value holds, where only the studio can tell its kind: a text, a number, a file or none. */
export const HeldValue = Schema.NullOr(Schema.Union([ShortText, ValueNumber]));

export type HeldValue = typeof HeldValue.Type;
