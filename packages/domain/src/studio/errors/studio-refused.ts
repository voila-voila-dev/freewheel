import { Schema } from "effect";

/** The studio did not do what it was asked: nothing changed. */
export class StudioRefused extends Schema.TaggedError<StudioRefused>()(
	"StudioRefused",
	{ reason: Schema.String },
) {}
