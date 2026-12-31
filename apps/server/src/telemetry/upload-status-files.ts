import { open, rename } from "node:fs/promises";
import { join } from "node:path";
import { StoreFailed } from "@freewheel/domain/telemetry/errors/store-failed";
import type { BoxId } from "@freewheel/domain/telemetry/value-objects/box-id";
import { Effect, Semaphore } from "effect";

/** What the archiver, of another user but the same group, may read. */
const MODE = 0o640;

const replace = async (path: string, text: string): Promise<void> => {
	const next = `${path}.next`;
	const file = await open(next, "w", MODE);
	try {
		await file.writeFile(text);
		await file.sync();
	} finally {
		await file.close();
	}
	await rename(next, path);
};

/**
 * Writes each box's upload status to `<directory>/<box>.json`, whole or not at all: `freewheel-archiver` reads the
 * recordings' real names there (`FREEWHEEL_ARCHIVE_NAMES_DIR`).
 */
export const uploadStatusFiles = (directory: string) => {
	// Two at once would write the same `.next`.
	const oneAtATime = Semaphore.makeUnsafe(1);
	return (box: BoxId, upload: string): Effect.Effect<void, StoreFailed> =>
		Effect.tryPromise({
			try: () => replace(join(directory, `${box}.json`), `${upload}\n`),
			catch: (error) =>
				new StoreFailed({
					reason: error instanceof Error ? error.message : String(error),
				}),
		}).pipe(Effect.uninterruptible, oneAtATime.withPermits(1));
};
