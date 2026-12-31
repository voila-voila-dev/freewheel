import { describe, expect, it } from "bun:test";
import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { statusSentences } from "#status/status-sentences.ts";

const NOW_MS = 1_800_000_000_000;

const upload = (overrides: Partial<UploadStatus>): UploadStatus => ({
	connection: "connected",
	upload: "uploading",
	safe_recordings: 3,
	total_recordings: 5,
	safe_bytes: 18e9,
	total_bytes: 30e9,
	rate_bps: 12_800_000,
	remaining_s: 7500,
	recordings: [],
	...overrides,
});

const said = (status: UploadStatus | null) =>
	statusSentences({
		nowMs: NOW_MS,
		boxes: [
			{
				box: "3f2a9c01bb".padEnd(64, "0"),
				lastNewsMs: NOW_MS - 4_000,
				lastPositionMs: NOW_MS - 7_260_000,
				upload: status,
			},
		],
		freeBytes: 61.4e9,
	});

describe("statusSentences", () => {
	it("says all of it at a glance", () => {
		expect(said(upload({}))).toBe(
			[
				"Box 3f2a9c01b: last news 4 s ago",
				"  Recordings: 3 of 5 safe, 12 GB left, about 2 h 05",
				"  Last position: 2 h 01 ago",
				"Server: 61 GB free",
				"",
			].join("\n"),
		);
	});

	it.each([
		[null, "the box's sender is not running"],
		[upload({ total_recordings: 0, safe_recordings: 0 }), "none"],
		[upload({ safe_recordings: 5, upload: "all_safe" }), "all 5 safe"],
		[upload({ remaining_s: null }), "3 of 5 safe, 12 GB left\n"],
		[upload({ upload: "waiting" }), "left, waiting for a connection"],
		[upload({ upload: "server_disk_full" }), "left, the server's disk is full"],
		[
			upload({ upload: "server_refuses" }),
			"left, the server takes no recordings",
		],
	])("says how the recordings stand (%#)", (status, words) => {
		expect(said(status)).toContain(`Recordings: `);
		expect(said(status)).toContain(words);
	});

	it("says when no box was ever heard", () => {
		expect(statusSentences({ nowMs: NOW_MS, boxes: [], freeBytes: 512 })).toBe(
			"No news from any box yet\nServer: 512 bytes free\n",
		);
	});
});
