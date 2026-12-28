import { Schema } from "effect";

/** What programs call a thing of a show: 1 to 64 lower-case letters, digits and dashes. */
export const Id = Schema.String.check(
	Schema.isPattern(/^[a-z0-9-]{1,64}$/),
).pipe(Schema.brand("StudioId"));

export type Id = typeof Id.Type;
