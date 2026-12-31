import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import { StudioCommand } from "#studio/value-objects/studio-command.ts";

const decode = Schema.decodeUnknownSync(StudioCommand, {
	onExcessProperty: "error",
});

describe("StudioCommand", () => {
	// The studio's own tests obey the same file (crates/studio/tests/commands.rs).
	it("reads every command the studio obeys", async () => {
		const commands: unknown = await Bun.file(
			new URL("../../../fixtures/studio-commands.json", import.meta.url),
		).json();
		expect<unknown>(
			Schema.decodeUnknownSync(Schema.Array(StudioCommand))(commands),
		).toEqual(commands);
	});

	it.each([
		{ do: "dance" },
		{ do: "start", now: true },
		{ do: "choose", output: "stream" },
		{ do: "choose", output: "stream", scene: "../x" },
		{ do: "mute", output: null, muted: "yes" },
		{ do: "event", event: "goal", said: { player: [10] } },
	])("refuses %j", (command) => {
		expect(() => decode(command)).toThrow();
	});
});
