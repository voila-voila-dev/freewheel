import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type {
	PlatformNews,
	StudioNews,
} from "@freewheel/domain/studio/value-objects/studio-news";
import { rate, span } from "#amounts.ts";
import { fill, type Messages } from "#messages.ts";

/** A picture made later than this is worth a word: a stream stands far more. */
export const LATE_FROM_MS = 500;

/** Bits a second given by everything that films. */
export const receivedBps = (news: StudioNews): number =>
	news.figures.inputs.reduce((sum, input) => sum + input.bps, 0);

export const platformWords = (
	platform: PlatformNews,
	messages: Messages,
): string => {
	const words = {
		accepted: messages.platformAccepted,
		waiting: messages.platformWaiting,
		connecting: messages.platformConnecting,
		idle: "{name}",
		ended: "{name}",
	}[platform.state];
	return fill(words, { name: platform.name });
};

/** Whether a live is on, and since when. */
export const onAirWords = (
	news: StudioNews | null,
	show: Show | null,
	messages: Messages,
): string => {
	switch (news?.state.onAir) {
		case undefined:
			return messages.studioSilent;
		case "live":
			return fill(messages.liveFor, {
				span: span(news.figures.liveMs / 1000, messages),
			});
		case "stopped":
			return messages.liveStopped;
		case "ready":
			return show?.live.startsWithACamera === false
				? messages.liveReadyByHand
				: messages.liveReady;
	}
};

/** The live in one line: `LIVE for 2 h 14 · YouTube ✓ · Twitch ✓ · box: 3.1 Mbit/s`. */
export const liveSentence = (
	news: StudioNews | null,
	show: Show | null,
	messages: Messages,
): string => {
	const parts = [onAirWords(news, show, messages)];
	if (news !== null) {
		if (news.state.onAir === "live") {
			parts.push(
				...news.state.platforms.map((one) => platformWords(one, messages)),
			);
		}
		const isThere = news.state.cameras.some(({ through }) => through !== null);
		parts.push(
			isThere
				? fill(messages.boxRate, { rate: rate(receivedBps(news), messages) })
				: messages.boxAway,
		);
		if (news.figures.lateMs >= LATE_FROM_MS) {
			parts.push(
				fill(messages.studioLate, {
					span: span(Math.ceil(news.figures.lateMs / 1000), messages),
				}),
			);
		}
	}
	return parts.join(" · ");
};
