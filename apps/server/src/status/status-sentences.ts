import { ago, size } from "@freewheel/at-a-glance/amounts";
import { liveSentence } from "@freewheel/at-a-glance/live-sentence";
import { messagesByLanguage } from "@freewheel/at-a-glance/messages";
import { recordingsSentence } from "@freewheel/at-a-glance/recordings-sentence";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import type { StudioView } from "#studio/studio-control.ts";

const BOX_NAME_LETTERS = 9;
const messages = messagesByLanguage.en;

/** Where all of it stands, in plain words; without a studio, nothing is said of the live. Never where the rider is. */
export const statusSentences = (
	server: ServerNews,
	studio: StudioView | null,
): string => {
	const since = (ms: number) => ago(ms, server.nowMs, messages);
	const boxes = server.boxes.flatMap((news) => [
		`Box ${news.box.slice(0, BOX_NAME_LETTERS)}: last news ${since(news.lastNewsMs)}`,
		`  Recordings: ${recordingsSentence(news.upload, messages)}`,
		`  Last position: ${news.lastPositionMs === null ? "none yet" : since(news.lastPositionMs)}`,
	]);
	return [
		...(studio === null
			? []
			: [liveSentence(studio.news, studio.show, messages)]),
		...(boxes.length === 0 ? ["No news from any box yet"] : boxes),
		`Server: ${size(server.freeBytes, messages)} free`,
		"",
	].join("\n");
};
