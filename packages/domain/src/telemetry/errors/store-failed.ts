import { Schema } from "effect";

/** The disk or its database refused: nothing was kept. */
export class StoreFailed extends Schema.TaggedError<StoreFailed>()(
	"StoreFailed",
	{ reason: Schema.String },
) {}
