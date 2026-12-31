import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { size, span } from "#amounts.ts";
import { fill, type Messages } from "#messages.ts";

/** How the recordings of a box stand; `null` when its sender is not running. */
export const recordingsSentence = (
	upload: UploadStatus | null,
	messages: Messages,
): string => {
	if (upload === null) {
		return messages.recordingsSilent;
	}
	if (upload.total_recordings === 0) {
		return messages.recordingsNone;
	}
	if (upload.safe_recordings === upload.total_recordings) {
		return fill(messages.recordingsAllSafe, { total: upload.total_recordings });
	}
	const left = fill(messages.recordingsLeft, {
		safe: upload.safe_recordings,
		total: upload.total_recordings,
		size: size(upload.total_bytes - upload.safe_bytes, messages),
	});
	switch (upload.upload) {
		case "uploading":
			return upload.remaining_s === null
				? left
				: `${left}, ${fill(messages.recordingsAbout, { span: span(upload.remaining_s, messages) })}`;
		case "server_disk_full":
			return `${left}, ${messages.recordingsDiskFull}`;
		case "server_refuses":
			return `${left}, ${messages.recordingsRefused}`;
		default:
			return `${left}, ${messages.recordingsWaiting}`;
	}
};
