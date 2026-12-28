import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import { Show } from "#studio/value-objects/show.ts";

// The files the studio's own tests read (crates/studio/tests).
const read = (name: string): Promise<unknown> =>
	Bun.file(
		new URL(`../../../fixtures/show-${name}.json`, import.meta.url),
	).json();

const everyField = await read("every-field");

const options = { onExcessProperty: "error" } as const;
const decode = Schema.decodeUnknownSync(Show, options);
const encode = Schema.encodeSync(Show, options);

describe("Show", () => {
	it.each(["every-field", "bike", "match", "podcast"])(
		"keeps every field of the show %s",
		async (name) => {
			const show = await read(name);
			expect<unknown>(encode(decode(show))).toEqual(show);
		},
	);

	it.each([
		['"opacity":0.75', '"opacity":2'],
		['"logo.png"', '"../secret"'],
		['"#ffcc00"', '"yellow"'],
		['"version":1', '"version":2'],
		['"version":1', '"version":1,"extra":0'],
		['"first":"camera"', '"first":"Camera"'],
		['"picturesPerSecond":30', '"picturesPerSecond":29'],
		['"width":1280', '"width":1281'],
		['"start":-1.5', '"start":"none"'],
		['"decimals":1', '"decimals":1.5'],
		['"lastsSeconds":2.5', '"lastsSeconds":0'],
		['"kind":"keep"', '"kind":"forget"'],
	])("refuses what the studio refuses: %s as %s", (from, to) => {
		const text = JSON.stringify(everyField);
		expect(text).toContain(from);
		expect(() => decode(JSON.parse(text.replace(from, to)))).toThrow();
	});
});
