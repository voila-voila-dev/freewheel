import { Schema } from "effect";
import { Show } from "#studio/value-objects/show.ts";
import { StudioNews } from "#studio/value-objects/studio-news.ts";
import { ServerNews } from "#telemetry/value-objects/server-news.ts";

/** What a page of the control room is told: what changed since the last time, everything the first time. */
export const RoomUpdate = Schema.Struct({
	/** `null` until the studio was heard once. */
	show: Schema.optionalKey(Schema.NullOr(Show)),
	/** `null` while the studio does not answer. */
	studio: Schema.optionalKey(Schema.NullOr(StudioNews)),
	server: Schema.optionalKey(ServerNews),
});

export type RoomUpdate = typeof RoomUpdate.Type;
