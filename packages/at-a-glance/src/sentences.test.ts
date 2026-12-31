import { describe, expect, it } from "bun:test";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { rate, size, span } from "#amounts.ts";
import { liveSentence } from "#live-sentence.ts";
import { messagesByLanguage } from "#messages.ts";
import { recordingsSentence } from "#recordings-sentence.ts";

const { en, fr } = messagesByLanguage;

const news = (
	state: Record<string, unknown> = {},
	figures: Record<string, unknown> = {},
) =>
	({
		state: {
			onAir: "live",
			cameras: [{ id: "bike", through: "freewheel" }],
			outputs: [],
			values: {},
			platforms: [
				{ output: "stream", name: "YouTube", state: "accepted", problem: null },
				{ output: "stream", name: "Twitch", state: "waiting", problem: "late" },
			],
			...state,
		},
		figures: {
			liveMs: 8_050_000,
			lateMs: 0,
			inputs: [{ id: "freewheel", bps: 3_120_000 }],
			...figures,
		},
	}) as unknown as StudioNews;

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

describe("amounts", () => {
	it("are short, and written as each language does", () => {
		expect([0, 999, 1200, 61.4e9].map((bytes) => size(bytes, en))).toEqual([
			"0 bytes",
			"999 bytes",
			"1.2 kB",
			"61 GB",
		]);
		expect(size(3.14e9, fr)).toBe("3,1 Go");
		expect([0, 850_000, 3_120_000].map((bps) => rate(bps, fr))).toEqual([
			"0 kbit/s",
			"850 kbit/s",
			"3,1 Mbit/s",
		]);
		expect([-3, 59, 60, 7500, 200_000].map((s) => span(s, fr))).toEqual([
			"0 s",
			"59 s",
			"1 min",
			"2 h 05",
			"2 jours",
		]);
	});
});

describe("liveSentence", () => {
	it("says the live at a glance", () => {
		expect(liveSentence(news(), null, en)).toBe(
			"LIVE for 2 h 14 · YouTube ✓ · Twitch cut, trying again · box: 3.1 Mbit/s",
		);
		expect(liveSentence(news(), null, fr)).toBe(
			"EN DIRECT depuis 2 h 14 · YouTube ✓ · Twitch coupé, nouvel essai · boîtier : 3,1 Mbit/s",
		);
	});

	it("says what is missing", () => {
		const away = news({ cameras: [{ id: "bike", through: null }] });
		expect(liveSentence(away, null, en)).toEndWith("box: away");
		expect(liveSentence(news({}, { lateMs: 1200 }), null, en)).toEndWith(
			"studio late by 2 s",
		);
		expect(liveSentence(null, null, en)).toBe("The studio does not answer");
		expect(liveSentence(news({ onAir: "stopped" }), null, en)).toBe(
			"No live: stopped by hand · box: 3.1 Mbit/s",
		);
	});
});

describe("recordingsSentence", () => {
	it.each([
		[null, "the box's sender is not running"],
		[upload({ total_recordings: 0, safe_recordings: 0 }), "none"],
		[upload({ safe_recordings: 5, upload: "all_safe" }), "all 5 safe"],
		[upload({}), "3 of 5 safe, 12 GB left, about 2 h 05"],
		[upload({ remaining_s: null }), "3 of 5 safe, 12 GB left"],
		[
			upload({ upload: "waiting" }),
			"3 of 5 safe, 12 GB left, waiting for a connection",
		],
		[
			upload({ upload: "server_disk_full" }),
			"3 of 5 safe, 12 GB left, the server's disk is full",
		],
		[
			upload({ upload: "server_refuses" }),
			"3 of 5 safe, 12 GB left, the server takes no recordings",
		],
	])("says how they stand (%#)", (status, words) => {
		expect(recordingsSentence(status, en)).toBe(words);
	});
});

describe("messages", () => {
	it("leave the same blanks in every language", () => {
		const blanks = (messages: typeof en) =>
			Object.entries(messages).map(([name, message]) => [
				name,
				(message.match(/\{\w+\}/g) ?? []).toSorted(),
			]);
		expect(blanks(fr)).toEqual(blanks(en));
	});
});
