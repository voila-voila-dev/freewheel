import { describe, expect, it } from "bun:test";
import type { RoomUpdate } from "@freewheel/domain/studio/value-objects/room-update";
import { Show } from "@freewheel/domain/studio/value-objects/show";
import { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { Schema } from "effect";
import { renderToStaticMarkup } from "react-dom/server";
import { ControlRoomView } from "#/control-room/control-room.tsx";
import { emptyRoom, follow, type Room } from "#/control-room/room.ts";
import { httpRoomLink } from "#/control-room/room-link.ts";
import type { RoomControls } from "#/control-room/use-room.ts";
import {
	MessagesContext,
	messagesByLanguage,
	messagesFor,
} from "#/i18n/messages.ts";

const FIXTURES = new URL(
	"../../../../packages/domain/fixtures/",
	import.meta.url,
);
const fixture = (name: string): Promise<unknown> =>
	Bun.file(new URL(name, FIXTURES)).json();
const bike = Schema.decodeUnknownSync(Show)(await fixture("show-bike.json"));
const match = Schema.decodeUnknownSync(Show)(await fixture("show-match.json"));
const decodeNews = Schema.decodeUnknownSync(StudioNews);
const matchNews = decodeNews(await fixture("studio-news.json"));

const NOW_MS = 1_800_000_000_000;
const { fr } = messagesByLanguage;

const upload: UploadStatus = {
	connection: "connected",
	upload: "uploading",
	safe_recordings: 3,
	total_recordings: 5,
	safe_bytes: 18e9,
	total_bytes: 30e9,
	rate_bps: 12_800_000,
	remaining_s: 7500,
	recordings: [],
};

const server = (overrides: Partial<ServerNews> = {}): ServerNews => ({
	nowMs: NOW_MS,
	boxes: [
		{
			box: "3f2a9c01bb",
			lastNewsMs: NOW_MS - 4000,
			lastPositionMs: NOW_MS - 9000,
			upload,
		},
	],
	freeBytes: 61e9,
	...overrides,
});

/** A bike live where all is well, but for what is said otherwise. */
const news = ({
	state = {},
	output = {},
	figures = {},
}: {
	state?: Record<string, unknown>;
	output?: Record<string, unknown>;
	figures?: Record<string, unknown>;
} = {}): StudioNews =>
	decodeNews({
		state: {
			onAir: "live",
			cameras: [{ id: "bike", through: "freewheel" }],
			outputs: [
				{
					id: "stream",
					shown: "camera",
					chosen: "camera",
					private: false,
					locked: false,
					muted: false,
					...output,
				},
			],
			values: { time: "", distance: 42, speed: 21, message: "" },
			platforms: [
				{ output: "stream", name: "YouTube", state: "accepted", problem: null },
				{ output: "stream", name: "Twitch", state: "accepted", problem: null },
			],
			...state,
		},
		figures: {
			liveMs: 8_050_000,
			lateMs: 12,
			inputs: [
				{ id: "freewheel", bps: 3_120_000 },
				{ id: "srtla", bps: 0 },
			],
			...figures,
		},
	});

const quiet: RoomControls = {
	ask: () => {},
	isAsked: () => false,
	problem: null,
};

const draw = (
	room: Room,
	controls: Partial<RoomControls> = {},
	messages = fr,
): string =>
	renderToStaticMarkup(
		<MessagesContext value={messages}>
			<ControlRoomView
				room={room}
				controls={{ ...quiet, ...controls }}
				link={httpRoomLink}
			/>
		</MessagesContext>,
	).replaceAll("&#x27;", "'");

const room = (studio: StudioNews | null, overrides: RoomUpdate = {}): Room =>
	follow(emptyRoom, { show: bike, studio, server: server(), ...overrides });

/** The buttons, each with its attributes and words. */
const buttons = (page: string) =>
	[...page.matchAll(/<button ([^>]*)>(.*?)<\/button>/g)].map(
		([, attributes = "", inside = ""]) => ({
			attributes,
			words: inside
				.replaceAll(/<[^>]+>/g, " ")
				.trim()
				.replaceAll(/ +/g, " "),
		}),
	);
const button = (page: string, words: string) => {
	const found = buttons(page).find((one) => one.words.startsWith(words));
	if (found === undefined) throw new Error(`no button ${words}`);
	return found;
};
const notices = (page: string) =>
	[...page.matchAll(/<p class="notice (\w+)"[^>]*>(.*?)<\/p>/g)].map(
		([, tone, text]) => [tone, text],
	);

describe("the control room", () => {
	it("says it is connecting", () => {
		const page = draw(emptyRoom);
		expect(page).toContain("Connexion au serveur…");
		expect(notices(page)).toEqual([]);
	});

	it("shows a live where all is well at a glance, without a word too many", () => {
		const page = draw(room(news()));
		expect(page).toContain("EN DIRECT depuis 2 h 14");
		expect(page).toContain("YouTube ✓");
		expect(page).toContain("Twitch ✓");
		expect(page).toContain("boîtier : 3,1 Mbit/s");
		expect(page).toContain("À l'antenne · Camera");
		expect(page).toContain("3 sur 5 à l'abri, encore 12 Go, environ 2 h 05");
		expect(notices(page)).toEqual([]);
	});

	it("offers the scenes, the private one apart", () => {
		const page = draw(room(news()));
		const words = buttons(page).map((one) => one.words);
		expect(words).toContain("Camera À l'antenne");
		expect(words).toContain("Camera + info");
		expect(words).toContain("Back soon");
		expect(words).not.toContain("Private");
		expect(words).toContain("Privé Cache la caméra");
	});

	it("says which scene comes back after a cue", () => {
		const page = draw(room(news({ output: { shown: "camera-info" } })));
		expect(button(page, "Camera + info").words).toEndWith("À l'antenne");
		expect(button(page, "Camera R").words).toBe("Camera Revient ensuite");
	});

	it("says when the page lost the server, and nothing of what is old", () => {
		const page = draw({
			...room(news({ figures: { lateMs: 3000 } })),
			link: "lost",
		});
		expect(notices(page)).toEqual([["bad", fr.room.pageLost]]);
		expect(page).toContain("is-old");
	});

	it("says when the studio does not answer, and still offers Private", () => {
		const page = draw(room(null));
		expect(notices(page)).toEqual([["bad", fr.room.studioSilent]]);
		expect(button(page, "Privé").attributes).not.toContain("disabled");
		expect(page).not.toContain("Lancer le live");
	});

	it("waits for a camera, and lets somebody start without it", () => {
		const page = draw(room(news({ state: { onAir: "ready" } })));
		expect(page).toContain("Pas de live : la caméra en lancera un");
		expect(button(page, "Lancer le live").attributes).not.toContain("disabled");
		expect(button(page, "Camera + info").attributes).toContain("disabled");
		expect(button(page, "Couper le son").attributes).toContain("disabled");
		expect(button(page, "Privé").attributes).not.toContain("disabled");
	});

	it("says a live was stopped by hand", () => {
		const page = draw(room(news({ state: { onAir: "stopped" } })));
		expect(page).toContain("Pas de live : arrêté à la main");
	});

	it("says what viewers see while the camera is away", () => {
		const page = draw(
			room(
				news({
					state: { cameras: [{ id: "bike", through: null }] },
					output: { shown: "back-soon" },
				}),
			),
		);
		expect(notices(page)).toEqual([
			[
				"bad",
				"Pas d'image de la caméra : les spectateurs voient « Back soon ».",
			],
		]);
		expect(page).toContain("boîtier : absent");
	});

	it("does not say viewers see the waiting scene before they do", () => {
		const cameras = [{ id: "bike", through: null }];
		const page = draw(room(news({ state: { cameras } })));
		expect(notices(page)).toEqual([["warning", fr.room.cameraMissingNow]]);
	});

	it("says when the camera comes by its backup", () => {
		const cameras = [{ id: "bike", through: "srtla" }];
		const page = draw(room(news({ state: { cameras } })));
		expect(notices(page)).toEqual([
			["warning", "Bike passe par son entrée de secours (srtla)."],
		]);
	});

	it("says it is private, and asks twice before the camera is seen again", () => {
		const page = draw(
			room(news({ output: { shown: "private", private: true } })),
		);
		expect(notices(page)).toEqual([["private", fr.room.privateOn]]);
		expect(button(page, "Revenir à l'antenne").attributes).toContain(
			"is-private",
		);
	});

	it("says the sound is off", () => {
		const page = draw(room(news({ output: { muted: true } })));
		expect(notices(page)).toEqual([["warning", fr.room.soundOff]]);
		expect(button(page, "Remettre le son").attributes).toContain(
			'aria-pressed="true"',
		);
	});

	it("says which platform is cut, and why", () => {
		const platforms = [
			{
				output: "stream",
				name: "Twitch",
				state: "waiting",
				problem: "it closed the connection",
			},
		];
		const page = draw(room(news({ state: { platforms } })));
		expect(page).toContain("Twitch coupé, nouvel essai");
		expect(notices(page)).toEqual([
			[
				"bad",
				"Twitch est coupé, le studio réessaie : it closed the connection",
			],
		]);
	});

	it("says the server is too slow", () => {
		const page = draw(room(news({ figures: { lateMs: 1200 } })));
		expect(notices(page)).toEqual([
			[
				"bad",
				"Le serveur est trop lent : les images partent avec 2 s de retard.",
			],
		]);
	});

	it("says the server's disk is full, or soon", () => {
		const full = server();
		const [box] = full.boxes;
		if (box === undefined) throw new Error("no box");
		const boxes = [
			{ ...box, upload: { ...upload, upload: "server_disk_full" as const } },
		];
		expect(notices(draw(room(news(), { server: { ...full, boxes } })))).toEqual(
			[["bad", fr.room.diskFull]],
		);
		expect(
			notices(draw(room(news(), { server: server({ freeBytes: 5e9 }) }))),
		).toEqual([
			["warning", "Le disque du serveur est presque plein : 5,0 Go libres."],
		]);
	});

	it("shows the text on screen, and lets only the values made for it be changed", () => {
		const values = { time: "", distance: 42, speed: 21, message: "Bonjour" };
		const page = draw(room(news({ state: { values } })));
		expect(page).toContain('<p class="held">Bonjour</p>');
		expect(button(page, "Effacer").attributes).not.toContain("disabled");
		expect(page).not.toContain("Distance");
	});

	it("shows what was refused, and what was not heard", () => {
		const refused = { kind: "refused", reason: "no such scene" } as const;
		expect(notices(draw(room(news()), { problem: refused }))).toEqual([
			["bad", "Le studio a refusé : no such scene"],
		]);
		expect(
			notices(draw(room(news()), { problem: { kind: "notHeard" } })),
		).toEqual([["bad", fr.room.notHeard]]);
	});

	it("marks the button that waits for its answer", () => {
		const page = draw(room(news()), {
			isAsked: (command) =>
				command.do === "choose" && command.scene === "camera-info",
		});
		expect(button(page, "Camera + info").attributes).toContain(
			'aria-busy="true"',
		);
		expect(button(page, "Back soon").attributes).toContain('aria-busy="false"');
	});

	it("holds another show as well: several cameras, screens and lists", () => {
		const page = draw(room(matchNews, { show: match }));
		const words = buttons(page).map((one) => one.words);
		expect(words).toContain("Giant screen");
		expect(words).toContain("10 · Alex Durand");
		expect(words).toContain("Corner 5 s à l'antenne");
		// Drawn for the giant screen, not for the stream.
		expect(words).not.toContain("Player's card");
		expect(page).toContain("Close : absente");
		expect(page).toContain('aria-label="Home: Un de plus"');
	});
});

describe("messages", () => {
	it("leave the same blanks in every language", () => {
		const blanks = (messages: Readonly<Record<string, string>>) =>
			Object.entries(messages).map(([name, message]) => [
				name,
				(message.match(/\{\w+\}/g) ?? []).toSorted(),
			]);
		expect(blanks(fr.room)).toEqual(blanks(messagesByLanguage.en.room));
	});

	it("are in the browser's first language there is", () => {
		expect(messagesFor(["de-DE", "fr-CA", "en"]).language).toBe("fr");
		expect(messagesFor(["de"]).language).toBe("en");
	});
});
