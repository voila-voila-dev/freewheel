import { Schema } from "effect";

/** The studio did not answer: what was asked may have been done or not. */
export class StudioUnavailable extends Schema.TaggedError<StudioUnavailable>()(
	"StudioUnavailable",
	{},
) {}
