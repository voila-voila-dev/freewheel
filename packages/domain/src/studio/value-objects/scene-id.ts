import { Schema } from "effect";

/** What programs call a scene: 1 to 64 lower-case letters, digits and dashes. */
export const SceneId = Schema.String.check(
	Schema.isPattern(/^[a-z0-9-]{1,64}$/),
).pipe(Schema.brand("SceneId"));

export type SceneId = typeof SceneId.Type;
