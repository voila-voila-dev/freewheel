import { describe, expect, it } from "bun:test";
import { statusSentences } from "#status/status-sentences.ts";

const NOW_MS = 1_800_000_000_000;

describe("statusSentences", () => {
	it("says all of it at a glance", () => {
		const server = {
			nowMs: NOW_MS,
			boxes: [
				{
					box: "3f2a9c01bb".padEnd(64, "0"),
					lastNewsMs: NOW_MS - 4_000,
					lastPositionMs: NOW_MS - 7_260_000,
					upload: null,
				},
			],
			freeBytes: 61.4e9,
		};
		expect(statusSentences(server, { show: null, news: null })).toBe(
			[
				"The studio does not answer",
				"Box 3f2a9c01b: last news 4 s ago",
				"  Recordings: the box's sender is not running",
				"  Last position: 2 h 01 ago",
				"Server: 61 GB free",
				"",
			].join("\n"),
		);
	});

	it("says when no box was ever heard", () => {
		expect(
			statusSentences({ nowMs: NOW_MS, boxes: [], freeBytes: 512 }, null),
		).toBe("No news from any box yet\nServer: 512 bytes free\n");
	});
});
