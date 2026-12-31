import { mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { BunHttpServer, BunRuntime } from "@effect/platform-bun";
import { Effect, Layer } from "effect";
import { HttpRouter } from "effect/http";
import { agentSettings } from "#agent-settings.ts";
import { batchRoutes } from "#telemetry/batch-routes.ts";
import { httpTelemetryServer } from "#telemetry/http-telemetry-server.ts";
import { keepDelivering } from "#telemetry/keep-delivering.ts";
import { keepReporting } from "#telemetry/keep-reporting.ts";
import { sqliteOutbox } from "#telemetry/sqlite-outbox.ts";
import { readUploadStatus } from "#telemetry/upload-status-file.ts";

/** What a batch of points may weigh. */
const MOST_BODY_BYTES = 8 * 1024 * 1024;
/** Its files say where the rider has been: for its own user and group only. */
const UMASK = 0o027;

const main = Effect.gen(function* () {
	const settings = yield* agentSettings;
	process.umask(UMASK);
	mkdirSync(settings.directory, { recursive: true });
	// Left by an agent that was killed.
	rmSync(settings.socket, { force: true });

	const socket = HttpRouter.serve(batchRoutes, { disableLogger: true }).pipe(
		Layer.provide(
			BunHttpServer.layer({
				unix: settings.socket,
				maxRequestBodySize: MOST_BODY_BYTES,
			}),
		),
	);
	const delivering = Layer.effectDiscard(
		keepDelivering(`${settings.pointsPeriodSeconds} seconds`).pipe(
			Effect.forkScoped,
		),
	);
	const reporting = Layer.effectDiscard(
		keepReporting(
			readUploadStatus(settings.uploadStatus),
			`${settings.statusPeriodSeconds} seconds`,
		).pipe(Effect.forkScoped),
	);
	yield* Effect.logInfo("freewheel agent started");
	return yield* Layer.launch(
		Layer.mergeAll(socket, delivering, reporting).pipe(
			Layer.provide(sqliteOutbox(join(settings.directory, "outbox.sqlite"))),
			Layer.provide(httpTelemetryServer(new URL(settings.serverUrl))),
		),
	);
});

BunRuntime.runMain(main);
