import { Schema } from "effect";
import { Id } from "#studio/value-objects/id.ts";
import { HeldValue } from "#studio/value-objects/value.ts";

/** `null` for every output. */
const Outputs = Schema.NullOr(Id);

/**
 * One thing a person or a program asks of the studio. The studio itself (`crates/studio`, `programme::Command`) has the
 * last word: it knows what its show has.
 */
export const StudioCommand = Schema.Union([
	Schema.Struct({ do: Schema.Literal("start") }),
	Schema.Struct({ do: Schema.Literal("stop") }),
	/** The scene people want on an output. */
	Schema.Struct({ do: Schema.Literal("choose"), output: Id, scene: Id }),
	/** Holds that scene: cues wait. */
	Schema.Struct({
		do: Schema.Literal("lock"),
		output: Id,
		locked: Schema.Boolean,
	}),
	/** *Private*: nothing of any camera, until a person leaves it. */
	Schema.Struct({
		do: Schema.Literal("hide"),
		output: Outputs,
		private: Schema.Boolean,
	}),
	Schema.Struct({
		do: Schema.Literal("mute"),
		output: Outputs,
		muted: Schema.Boolean,
	}),
	Schema.Struct({ do: Schema.Literal("set"), value: Id, to: HeldValue }),
	/** Something happened: its cues play. */
	Schema.Struct({
		do: Schema.Literal("event"),
		event: Id,
		said: Schema.Record(Id, HeldValue),
	}),
]);

export type StudioCommand = typeof StudioCommand.Type;
