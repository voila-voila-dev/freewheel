import { Schema } from "effect";

/** No good answer from the server: what was sent may have arrived or not, and is to be sent again. */
export class ServerUnavailable extends Schema.TaggedError<ServerUnavailable>()(
	"ServerUnavailable",
	{ reason: Schema.String },
) {}
