import { afterEach, beforeEach, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Effect } from "effect";
import { readUploadStatus } from "#telemetry/upload-status-file.ts";

const sample = await Bun.file(
	new URL(
		"../../../../packages/domain/fixtures/upload-status.json",
		import.meta.url,
	),
).json();

let directory: string;
let path: string;
beforeEach(() => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-status-"));
	path = join(directory, "status.json");
});
afterEach(() => rmSync(directory, { recursive: true }));

const read = () => Effect.runPromise(readUploadStatus(path));

describe("readUploadStatus", () => {
	it("gives what freewheel-sender wrote, as it is", async () => {
		const status = { ...sample, added_later: true };
		writeFileSync(path, JSON.stringify(status));
		expect<unknown>(await read()).toEqual(status);
	});

	it("says when nobody writes it any more", async () => {
		expect(await read()).toBeNull();
		writeFileSync(path, JSON.stringify(sample));
		const before = Date.now() / 1000 - 6;
		utimesSync(path, before, before);
		expect(await read()).toBeNull();
	});

	it("does not believe half a file", async () => {
		writeFileSync(path, '{"connection":"connec');
		expect(await read()).toBeNull();
	});
});
