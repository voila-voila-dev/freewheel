import { size, span } from "@freewheel/at-a-glance/amounts";
import { LATE_FROM_MS } from "@freewheel/at-a-glance/live-sentence";
import { fill } from "@freewheel/at-a-glance/messages";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import type { Room } from "#/control-room/room.ts";
import type { Messages } from "#/i18n/messages.ts";

const LITTLE_ROOM_BYTES = 20e9;

/** Something to know now. `bad`: viewers or people are affected; `private`: on purpose; `warning`: soon, or partly. */
export interface Notice {
	readonly tone: "bad" | "private" | "warning";
	readonly text: string;
}

const cameraNotices = (
	{ state }: StudioNews,
	show: Show,
	{ room }: Messages,
): ReadonlyArray<Notice> => {
	if (state.cameras.every(({ through }) => through === null)) {
		const [output] = show.outputs;
		const shown = state.outputs.find(({ id }) => id === output?.id)?.shown;
		// Its last picture stays for a moment, until the waiting scene takes its place.
		const isWaiting =
			output?.scenes.kind === "own" && output.scenes.waiting === shown;
		const scene = show.scenes.find(({ id }) => id === shown)?.name ?? "";
		if (state.onAir !== "live" || !isWaiting) {
			return [{ tone: "warning", text: room.cameraMissingNow }];
		}
		return [{ tone: "bad", text: fill(room.cameraAway, { scene }) }];
	}
	return state.cameras.flatMap(({ id, through }) => {
		const camera = show.cameras.find((one) => one.id === id);
		return through === null || camera?.inputs[0] === through
			? []
			: [
					{
						tone: "warning" as const,
						text: fill(room.cameraByBackup, {
							camera: camera?.name ?? id,
							input: through,
						}),
					},
				];
	});
};

const studioNotices = (
	news: StudioNews,
	show: Show,
	messages: Messages,
): ReadonlyArray<Notice> => {
	const { room, glance } = messages;
	const { state, figures } = news;
	const notices: Array<Notice> = [];
	if (state.outputs.some((output) => output.private)) {
		notices.push({ tone: "private", text: room.privateOn });
	}
	notices.push(...cameraNotices(news, show, messages));
	if (state.onAir === "live") {
		if (state.outputs.some((output) => output.muted)) {
			notices.push({ tone: "warning", text: room.soundOff });
		}
		for (const { state: how, name, problem } of state.platforms) {
			if (how === "waiting") {
				const words = { platform: name, problem: problem ?? "" };
				notices.push({ tone: "bad", text: fill(room.platformCut, words) });
			}
		}
		if (figures.lateMs >= LATE_FROM_MS) {
			const late = span(Math.ceil(figures.lateMs / 1000), glance);
			notices.push({ tone: "bad", text: fill(room.late, { span: late }) });
		}
	}
	return notices;
};

const serverNotices = (
	server: ServerNews,
	{ room, glance }: Messages,
): ReadonlyArray<Notice> => {
	if (
		server.boxes.some(({ upload }) => upload?.upload === "server_disk_full")
	) {
		return [{ tone: "bad", text: room.diskFull }];
	}
	if (server.freeBytes < LITTLE_ROOM_BYTES) {
		const words = { size: size(server.freeBytes, glance) };
		return [{ tone: "warning", text: fill(room.diskLow, words) }];
	}
	return [];
};

/** Everything that is not as it should be, the worst first. */
export const noticesOf = (
	{ link, show, studio, server }: Room,
	messages: Messages,
): ReadonlyArray<Notice> => {
	const { room } = messages;
	if (link === "connecting") {
		return [];
	}
	if (link === "lost") {
		// What it knew is old: nothing more is said of it.
		return [{ tone: "bad", text: room.pageLost }];
	}
	return [
		...(studio === null
			? [{ tone: "bad" as const, text: room.studioSilent }]
			: show === null
				? []
				: studioNotices(studio, show, messages)),
		...(server === null ? [] : serverNotices(server, messages)),
	];
};
