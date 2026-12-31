import { join } from "node:path";
import { BunRuntime } from "@effect/platform-bun";
import { Console, Effect } from "effect";
import { serve } from "#serve.ts";
import { DATABASE_FILE, directorySetting } from "#server-settings.ts";
import { readServerStatus } from "#status/server-status.ts";
import { statusSentences } from "#status/status-sentences.ts";

/** `freewheel-server status`: where all of it stands, in plain words. */
const status = Effect.gen(function* () {
	const directory = yield* directorySetting;
	yield* Console.log(
		statusSentences(readServerStatus(join(directory, DATABASE_FILE))).trimEnd(),
	);
});

const [command] = process.argv.slice(2);
if (command === undefined) {
	BunRuntime.runMain(serve);
} else if (command === "status") {
	BunRuntime.runMain(status);
} else {
	console.error("usage: freewheel-server [status]");
	process.exitCode = 2;
}
