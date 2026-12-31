import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import { UploadStatus } from "#telemetry/value-objects/upload-status.ts";

// `freewheel-sender`'s own tests read and write the same file (crates/bonding-sender/tests/upload_status.rs).
const sample: unknown = await Bun.file(
	new URL("../../../fixtures/upload-status.json", import.meta.url),
).json();

const options = { onExcessProperty: "error" } as const;

describe("UploadStatus", () => {
	it("is what freewheel-sender writes, field by field", () => {
		const status = Schema.decodeUnknownSync(UploadStatus, options)(sample);
		expect<unknown>(status).toEqual(sample);
	});
});
