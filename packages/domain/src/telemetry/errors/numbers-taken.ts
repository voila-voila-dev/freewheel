import { Schema } from "effect";

/**
 * The server holds other points under these numbers: the box's disk went back in time (a backup put back). Its
 * outbox needs a new name.
 */
export class NumbersTaken extends Schema.TaggedError<NumbersTaken>()(
	"NumbersTaken",
	{},
) {}
