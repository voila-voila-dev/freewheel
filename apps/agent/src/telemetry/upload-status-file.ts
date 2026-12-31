import { stat } from "node:fs/promises";
import { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { Effect, Schema } from "effect";

/** `freewheel-sender` writes it every second: older than this, nobody writes it any more. */
const STALE_AFTER_MS = 5000;

const isUploadStatus = Schema.is(UploadStatus);

const read = async (path: string): Promise<UploadStatus | null> => {
	const { mtimeMs } = await stat(path);
	// A clock set back since is no reason to doubt it.
	if (Date.now() - mtimeMs > STALE_AFTER_MS) {
		return null;
	}
	const status: unknown = await Bun.file(path).json();
	return isUploadStatus(status) ? status : null;
};

/** What `freewheel-sender` last wrote, as it is; `null` when it is not running. */
export const readUploadStatus = (
	path: string,
): Effect.Effect<UploadStatus | null> =>
	Effect.promise(() => read(path).catch(() => null));
