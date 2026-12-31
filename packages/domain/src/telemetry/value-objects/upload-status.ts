import { Schema } from "effect";

const Count = Schema.Int.check(Schema.isGreaterThanOrEqualTo(0));

/**
 * Where the upload of the recordings stands, as `freewheel-sender` writes it (`FREEWHEEL_UPLOAD_STATUS`,
 * `docs/technical/protocol/freewheel.md`): the names are its own.
 */
export const UploadStatus = Schema.Struct({
	connection: Schema.Literals(["no_network", "connecting", "connected"]),
	upload: Schema.Literals([
		"waiting",
		"uploading",
		"all_safe",
		"server_disk_full",
		"server_refuses",
	]),
	safe_recordings: Count,
	total_recordings: Count,
	safe_bytes: Count,
	total_bytes: Count,
	rate_bps: Count,
	remaining_s: Schema.NullOr(Count),
	recordings: Schema.Array(
		Schema.Struct({
			id: Schema.NullOr(Schema.String.check(Schema.isPattern(/^[0-9a-f]+$/))),
			name: Schema.String,
			bytes: Count,
			safe_bytes: Count,
			safe: Schema.Boolean,
			unreadable: Schema.Boolean,
		}),
	),
});

export type UploadStatus = typeof UploadStatus.Type;
