import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import { SceneCollection } from "#studio/value-objects/scene-collection.ts";

// The file the studio's own tests read (crates/studio/tests/scenes.rs).
const everyField: unknown = await Bun.file(
	new URL("../../../fixtures/scenes-every-field.json", import.meta.url),
).json();

const options = { onExcessProperty: "error" } as const;
const decode = Schema.decodeUnknownSync(SceneCollection, options);
const encode = Schema.encodeSync(SceneCollection, options);

describe("SceneCollection", () => {
	it("keeps every field of a scene file", () => {
		expect<unknown>(encode(decode(everyField))).toEqual(everyField);
	});

	it.each([
		['"opacity":0.75', '"opacity":2'],
		['"logo.png"', '"../secret"'],
		['"#ffcc00"', '"yellow"'],
		['"version":1', '"version":2'],
		['"version":1', '"version":1,"extra":0'],
		['"first":"camera"', '"first":"Camera"'],
	])("refuses what the studio refuses: %s as %s", (from, to) => {
		const text = JSON.stringify(everyField);
		expect(text).toContain(from);
		expect(() => decode(JSON.parse(text.replace(from, to)))).toThrow();
	});
});
