import { TelemetryServer } from "@freewheel/domain/telemetry/services/telemetry-server";
import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { type Duration, Effect } from "effect";
import { sayOnce } from "#telemetry/say-once.ts";

/** Unchanged, it is still sent this often: the server knows by it that the box is there. */
const SENT_AGAIN_AFTER_MS = 30_000;

/** Tells the server where the upload stands: when it changed, looked at every `period`. */
export const keepReporting = (
	readUpload: Effect.Effect<UploadStatus | null>,
	period: Duration.Input,
) =>
	Effect.gen(function* () {
		const server = yield* TelemetryServer;
		const say = sayOnce("sending the box's status");
		let received: string | null = null;
		let receivedAtMs = 0;
		const report = Effect.gen(function* () {
			const status = { upload: yield* readUpload };
			const text = JSON.stringify(status);
			// Not the wall clock: it jumps when the box learns the time.
			const nowMs = performance.now();
			if (text === received && nowMs - receivedAtMs < SENT_AGAIN_AFTER_MS) {
				return;
			}
			yield* server.report(status);
			received = text;
			receivedAtMs = nowMs;
			yield* say.worked;
		});
		return yield* report.pipe(
			Effect.catch((error) => say.failed(error.reason)),
			Effect.andThen(Effect.sleep(period)),
			Effect.forever,
		);
	});
