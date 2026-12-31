import { describe, expect, it } from "bun:test";
import { frameReader, requestFrame } from "#studio/frames.ts";

const previewFrame = (name: string, jpeg: number[]) => {
	const payload = [name.length, ...new TextEncoder().encode(name), ...jpeg];
	return Uint8Array.from([
		"p".charCodeAt(0),
		0,
		0,
		0,
		payload.length,
		...payload,
	]);
};

describe("frameReader", () => {
	it("puts messages together again, whatever the pieces", () => {
		const bytes = Uint8Array.from([
			...requestFrame({ show: "é" }),
			...previewFrame("outputs/stream", [255, 216, 1]),
			...requestFrame({ answer: 1 }),
		]);
		const expected = [
			{ kind: "json", json: { show: "é" } },
			{
				kind: "preview",
				name: "outputs/stream",
				jpeg: Uint8Array.from([255, 216, 1]),
			},
			{ kind: "json", json: { answer: 1 } },
		];
		for (const size of [1, 2, 7, bytes.length]) {
			const read = frameReader();
			const frames = [];
			for (let at = 0; at < bytes.length; at += size) {
				frames.push(...read(bytes.subarray(at, at + size)));
			}
			expect(frames).toEqual(expected as typeof frames);
		}
	});

	it("refuses what is not the studio's", () => {
		expect(() => frameReader()(new TextEncoder().encode("HTTP/1.1"))).toThrow();
		const endless = Uint8Array.from(["j".charCodeAt(0), 255, 255, 255, 255]);
		expect(() => frameReader()(endless)).toThrow();
	});
});
