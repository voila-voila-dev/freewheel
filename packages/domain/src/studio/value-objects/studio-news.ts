import { Schema } from "effect";
import { Id } from "#studio/value-objects/id.ts";
import { HeldValue } from "#studio/value-objects/value.ts";

/** `ready`: a camera's first picture starts a live. `stopped`: a person ended it, and only a person starts another soon. */
export const OnAir = Schema.Literals(["ready", "live", "stopped"]);

export type OnAir = typeof OnAir.Type;

export const PlatformNews = Schema.Struct({
	output: Id,
	name: Schema.String,
	/** `accepted`: the platform takes the stream, not that a viewer sees it. `idle`: no live. */
	state: Schema.Literals([
		"idle",
		"connecting",
		"accepted",
		"waiting",
		"ended",
	]),
	problem: Schema.NullOr(Schema.String),
});

export type PlatformNews = typeof PlatformNews.Type;

export const OutputNews = Schema.Struct({
	id: Id,
	/** The scene on air. */
	shown: Id,
	/** The one people want: it comes back after a cue, or with the cameras. `null` for an output that shows another's. */
	chosen: Schema.NullOr(Id),
	private: Schema.Boolean,
	locked: Schema.Boolean,
	muted: Schema.Boolean,
});

export type OutputNews = typeof OutputNews.Type;

/** Where the studio stands, as it says it (`crates/freewheel-studio`, `control`). */
export const StudioNews = Schema.Struct({
	/** Told as soon as it changes. */
	state: Schema.Struct({
		onAir: OnAir,
		/** `through`: the way in that gives pictures now, live or not. */
		cameras: Schema.Array(
			Schema.Struct({ id: Id, through: Schema.NullOr(Id) }),
		),
		outputs: Schema.Array(OutputNews),
		values: Schema.Record(Id, HeldValue),
		platforms: Schema.Array(PlatformNews),
	}),
	/** Told once a second. */
	figures: Schema.Struct({
		liveMs: Schema.Number,
		/** How long after its time a picture was made, at worst since the last news. */
		lateMs: Schema.Number,
		inputs: Schema.Array(Schema.Struct({ id: Id, bps: Schema.Number })),
	}),
});

export type StudioNews = typeof StudioNews.Type;
