import { Schema } from "effect";
import { UploadStatus } from "#telemetry/value-objects/upload-status.ts";

/** What a box says of itself. The server keeps the last one only. */
export const BoxStatus = Schema.Struct({
	/** `null` when nothing uploads the recordings: the box's sender is not running. */
	upload: Schema.NullOr(UploadStatus),
});

export type BoxStatus = typeof BoxStatus.Type;
