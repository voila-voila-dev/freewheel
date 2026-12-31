import { Schema } from "effect";
import { UploadStatus } from "#telemetry/value-objects/upload-status.ts";

/** What the server last heard of one box. Never where it is. */
export const BoxNews = Schema.Struct({
	box: Schema.String,
	lastNewsMs: Schema.Number,
	/** When the last position was measured. */
	lastPositionMs: Schema.NullOr(Schema.Number),
	upload: Schema.NullOr(UploadStatus),
});

export type BoxNews = typeof BoxNews.Type;

/** Where the server stands. Times are Unix milliseconds. */
export const ServerNews = Schema.Struct({
	nowMs: Schema.Number,
	boxes: Schema.Array(BoxNews),
	freeBytes: Schema.Number,
});

export type ServerNews = typeof ServerNews.Type;
