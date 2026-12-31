import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { BunHttpServer } from "@effect/platform-bun";
import { Effect, Layer } from "effect";
import { HttpRouter } from "effect/http";
import { DATABASE_FILE, serverSettings } from "#server-settings.ts";
import { parseBoxAddresses } from "#telemetry/box-addresses.ts";
import { sqliteTelemetryStore } from "#telemetry/sqlite-telemetry-store.ts";
import { telemetryRoutes } from "#telemetry/telemetry-routes.ts";
import { uploadStatusFiles } from "#telemetry/upload-status-files.ts";

/** What a request may weigh: a full delivery, or the status of some thousands of recordings. */
const MOST_BODY_BYTES = 2 * 1024 * 1024;
/** Its files say where the rider has been: for its own user and group only. */
const UMASK = 0o027;

/** The server, until it is stopped. */
export const serve = Effect.gen(function* () {
	const settings = yield* serverSettings;
	process.umask(UMASK);
	mkdirSync(settings.directory, { recursive: true });
	mkdirSync(settings.namesDirectory, { recursive: true });
	const boxes = parseBoxAddresses(readFileSync(settings.boxes, "utf8"));
	yield* Effect.logInfo(
		`freewheel server started: ${settings.address}:${settings.port}, ${boxes.size} boxes`,
	);
	return yield* Layer.launch(
		HttpRouter.serve(
			telemetryRoutes(boxes, uploadStatusFiles(settings.namesDirectory)),
			{ disableLogger: true },
		).pipe(
			Layer.provide(
				sqliteTelemetryStore(join(settings.directory, DATABASE_FILE)),
			),
			Layer.provide(
				BunHttpServer.layer({
					hostname: settings.address,
					port: settings.port,
					maxRequestBodySize: MOST_BODY_BYTES,
				}),
			),
		),
	);
});
