import { join } from "node:path";
import { parseArgs } from "node:util";
import { Phone } from "#phone.ts";
import {
	kill,
	note,
	prepare,
	prepareCamera,
	ROOT,
	run,
	startPlatforms,
	startServer,
	startStudio,
	stopAll,
	studioSaid,
	tellOfRecordings,
	untilStudioSays,
} from "#programs.ts";
import en from "../../../apps/web/messages/en.json" with { type: "json" };
import fr from "../../../apps/web/messages/fr.json" with { type: "json" };
import glanceEn from "../../../packages/at-a-glance/messages/en.json" with {
	type: "json",
};
import glanceFr from "../../../packages/at-a-glance/messages/fr.json" with {
	type: "json",
};

/** What plans/m2.md asks for: from the click to the change on air. */
const ON_AIR_WITHIN_MS = 500;
const TOUCHES = 20;
const BOX = "10.9.0.2";

const { values: options } = parseArgs({
	options: {
		show: { type: "string" },
		media: { type: "string" },
		/** A video for the camera, instead of a test picture. */
		camera: { type: "string" },
	},
});
const showPath =
	options.show ?? join(ROOT, "packages/domain/fixtures/show-bike.json");
const show: {
	scenes: ReadonlyArray<{ id: string; name: string }>;
	outputs: ReadonlyArray<{
		id: string;
		scenes: { first: string; waiting: string; private: string };
	}>;
	values: ReadonlyArray<{ name: string; kind: string; byHand: boolean }>;
} = await Bun.file(showPath).json();

let failures = 0;
const check = (what: string, isRight: boolean) => {
	note(`${isRight ? "ok   " : "FAIL "} ${what}`);
	failures += isRight ? 0 : 1;
};

const sceneName = (id: string) =>
	show.scenes.find((scene) => scene.id === id)?.name ?? id;

let stopFilming = async () => {};
const scenario = async () => {
	const [output] = show.outputs;
	if (output === undefined) throw new Error("a show without output");
	const { first, waiting, private: hidden } = output.scenes;
	const shows = (scene: string) => `output ${output.id} shows ${scene}`;
	const others = show.scenes.filter(
		({ id }) => ![first, waiting, hidden].includes(id),
	);
	const second = others[0]?.id ?? first;

	const film = await prepareCamera(options.camera ?? null);
	await tellOfRecordings();
	let server = await startServer(BOX);
	const phone = await Phone.open();
	const isFrench = await phone.has(glanceFr.studioSilent);
	const words = isFrench ? fr : en;
	const glance = isFrench ? glanceFr : glanceEn;
	const live = glance.liveFor.split("{")[0] ?? "";

	await phone.until(glance.studioSilent);
	check("without a studio, the page says so", true);
	await phone.picture("studio-silent");

	const platforms = startPlatforms();
	let studio = startStudio();
	await phone.until(glance.liveReady);
	check("the studio is there: the page says it is ready", true);
	await phone.picture("ready");

	stopFilming = film();
	await phone.until(live);
	await phone.until("YouTube ✓");
	await phone.until("Twitch ✓");
	check("the camera started the live, both platforms take it", true);
	// The camera's rate is the mean of a second.
	await Bun.sleep(2500);
	const previews = [`outputs/${output.id}`, "cameras/bike"];
	for (const preview of previews) {
		check(`a preview of ${preview}`, await phone.hasPreview(preview));
	}
	const addresses = new Set<string | null>();
	for (let look = 0; look < 40; look += 1) {
		addresses.add(await phone.previewAddress(previews[0] ?? ""));
		await Bun.sleep(50);
	}
	check(
		`${addresses.size} previews in 2 s`,
		addresses.size >= 5 && !addresses.has(null),
	);
	await phone.picture("live");

	const delays: number[] = [];
	const seen: number[] = [];
	for (let touch = 0; touch < TOUCHES; touch += 1) {
		const scene = touch % 2 === 0 ? second : first;
		const touchedMs = await phone.touch(sceneName(scene));
		delays.push((await untilStudioSays(shows(scene), touchedMs)) - touchedMs);
		await phone.until(`${words.onAir} · ${sceneName(scene)}`);
		seen.push(Date.now() - touchedMs);
		await Bun.sleep(150);
	}
	const middle = (all: number[]) =>
		all.toSorted((a, b) => a - b)[Math.floor(all.length / 2)] ?? 0;
	const worst = Math.max(...delays);
	note(
		`      from the touch to the change on air: ${middle(delays).toFixed(0)} ms, ${worst.toFixed(0)} ms at worst; the page says so after ${middle(seen).toFixed(0)} ms`,
	);
	check(
		`every scene was on air within ${ON_AIR_WITHIN_MS} ms`,
		worst <= ON_AIR_WITHIN_MS,
	);

	const text = show.values.find(
		({ kind, byHand }) => byHand && kind === "text",
	);
	if (text !== undefined) {
		const message = isFrench ? "Pause café au col" : "Coffee at the pass";
		await phone.write(text.name, message);
		await phone.touch(words.show);
		await phone.until(message);
		check("a text is on screen", true);
		await Bun.sleep(700);
		await phone.picture("text");
		await phone.scrollTo("top");
		await phone.picture("text-on-air");
		await phone.touch(words.clear);
		await phone.until(message, false);
	}

	await phone.touch(words.mute);
	await phone.until(words.soundOff);
	await phone.scrollTo("top");
	await phone.picture("muted");
	await phone.touch(words.unmute);
	await phone.until(words.soundOff, false);
	check("the sound was cut and came back", true);

	const hiddenAtMs = await phone.touch(words.private);
	const hidMs = (await untilStudioSays(shows(hidden), hiddenAtMs)) - hiddenAtMs;
	check(
		`Private: the camera is hidden ${hidMs.toFixed(0)} ms after the touch`,
		hidMs <= ON_AIR_WITHIN_MS,
	);
	await phone.until(words.privateOn);
	await phone.scrollTo("top");
	await Bun.sleep(500);
	await phone.picture("private");

	const killedMs = Date.now();
	await kill(studio);
	await phone.until(words.studioSilent);
	studio = startStudio();
	await phone.until(words.privateOn);
	await untilStudioSays(shows(hidden), killedMs);
	check(
		"the studio killed and back: still private, the camera never seen",
		!studioSaid(killedMs).some(({ what }) =>
			[first, second].some((scene) => what === shows(scene)),
		),
	);
	await phone.until(glance.boxAway, false);
	const onceMs = await phone.touch(words.leavePrivate);
	await phone.until(words.leavePrivateConfirm);
	await Bun.sleep(500);
	check(
		"one touch does not show the camera again",
		!studioSaid(onceMs).some(({ what }) => what === shows(first)),
	);
	const twiceMs = await phone.touch(words.leavePrivateConfirm);
	await untilStudioSays(shows(first), twiceMs);
	await phone.until(words.privateOn, false);
	check("two do", true);

	// Each took one stream until the studio was killed; new ones for what follows.
	await Promise.all(platforms.map(kill));
	const again = startPlatforms();
	await phone.until("YouTube ✓");
	await phone.until("Twitch ✓");
	const serverKilledMs = Date.now();
	await kill(server);
	await phone.until(words.pageLost);
	await phone.scrollTo("top");
	await phone.picture("page-lost");
	await phone.touch(words.private);
	await phone.until(words.notHeard);
	check("without the server, the page says what was not heard", true);
	await Bun.sleep(3000);
	server = await startServer(BOX);
	await phone.until(words.pageLost, false);
	await phone.until(live);
	check(
		"the server killed for some seconds: the page is back, the live never moved",
		studioSaid(serverKilledMs).length === 0 &&
			again.every(({ exitCode }) => exitCode === null),
	);

	await stopFilming();
	await phone.until(sceneName(waiting));
	await phone.until(glance.boxAway);
	await phone.scrollTo("top");
	await Bun.sleep(1500);
	await phone.picture("camera-away");
	stopFilming = film();
	await phone.until(glance.boxAway, false);
	await phone.until(`${words.onAir} · ${sceneName(first)}`);
	check("the camera away then back: the page follows", true);

	await phone.scrollTo("bottom");
	await phone.picture("bottom");
	await phone.touch(words.stop);
	await phone.until(words.stopConfirm);
	await phone.picture("stop-confirm");
	const stoppedMs = await phone.touch(words.stopConfirm);
	await untilStudioSays("studio stopped", stoppedMs);
	await phone.until(glance.liveStopped);
	await Bun.sleep(3000);
	check(
		"the live is ended by hand, and the camera does not start another",
		!studioSaid(stoppedMs).some(({ what }) => what === "studio live"),
	);
	await phone.scrollTo("top");
	await phone.picture("stopped");
	const late = studioSaid(0).filter(({ what }) =>
		what.startsWith("studio late"),
	);
	for (const { what } of late) note(`      ${what}`);
	phone.close();
	await stopFilming();
};

await run(["cargo", "build", "--quiet", "--release", "-p", "freewheel-studio"]);
await run([process.execPath, "run", "--filter", "@freewheel/web", "build"]);
prepare(showPath, options.media ?? null);
try {
	await scenario();
} catch (error) {
	check(error instanceof Error ? error.message : String(error), false);
} finally {
	await stopFilming();
	await stopAll();
}
note(failures === 0 ? "All good." : `${failures} checks failed.`);
process.exit(failures === 0 ? 0 : 1);
