import { join } from "node:path";
import { parseArgs } from "node:util";
import {
	note,
	PAGE,
	PICTURES,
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
} from "#programs.ts";

/** The iOS app (`apps/ios`) on a simulated iPhone, touched as a person would, with the real server and studio. */
const BOX = "10.9.0.2";
const PHONE = "Freewheel lab";

const { values: options } = parseArgs({
	options: {
		show: { type: "string" },
		media: { type: "string" },
		/** A video for the camera; `none` for a live without one. */
		camera: { type: "string" },
		language: { type: "string", default: "en" },
		model: { type: "string", default: "iPhone 17" },
		/** `light` or `dark`. */
		appearance: { type: "string", default: "light" },
		/** As `xcrun simctl ui <phone> content_size` names them. */
		text: { type: "string", default: "large" },
	},
});
const showPath =
	options.show ?? join(ROOT, "packages/domain/fixtures/show-bike.json");
const show: {
	scenes: ReadonlyArray<{ id: string; name: string }>;
	events: ReadonlyArray<{ id: string; name: string }>;
	outputs: ReadonlyArray<{
		id: string;
		scenes: { first: string; waiting: string; private: string };
	}>;
} = await Bun.file(showPath).json();
const [output] = show.outputs;
if (output === undefined) throw new Error("a show without output");
const { first, waiting, private: hidden } = output.scenes;
const second = show.scenes.find(
	({ id }) => ![first, waiting, hidden].includes(id),
);
if (second === undefined) throw new Error("a show with nothing to choose");
const [event] = show.events;
if (event === undefined) throw new Error("a show where nothing happens");
const hasCamera = options.camera !== "none";

let failures = 0;
const check = (what: string, isRight: boolean) => {
	note(`${isRight ? "ok   " : "FAIL "} ${what}`);
	failures += isRight ? 0 : 1;
};

/** On a busy machine a new simulator may be up before its installer: seen to before anything is tested. */
const INSTALL_TRIES = 5;
const installApp = async (phone: string): Promise<boolean> => {
	const app = join(
		ROOT,
		".cache/ios-build/Build/Products/Debug-iphonesimulator/Freewheel.app",
	);
	for (let attempt = 1; attempt <= INSTALL_TRIES; attempt++) {
		const { exitCode } = await Bun.$`xcrun simctl install ${phone} ${app}`
			.nothrow()
			.quiet();
		if (exitCode === 0) return true;
		note(`the simulator did not install the app (${attempt})`);
		await Bun.sleep(10_000);
	}
	return false;
};

/** A phone of its own: nobody's simulator is touched. */
const makePhone = async (): Promise<string> => {
	await Bun.$`xcrun simctl delete ${PHONE}`.nothrow().quiet();
	const made = await Bun.$`xcrun simctl create ${PHONE} ${options.model}`
		.quiet()
		.text();
	const phone = made.trim();
	await Bun.$`xcrun simctl bootstatus ${phone} -b`.quiet();
	await Bun.$`xcrun simctl ui ${phone} appearance ${options.appearance}`.quiet();
	await Bun.$`xcrun simctl ui ${phone} content_size ${options.text}`.quiet();
	await Bun.$`xcrun simctl status_bar ${phone} override --time 9:41 --batteryLevel 100 --batteryState charged`.quiet();
	return phone;
};

/** Platforms that take a live after the other, as the real ones. */
const keepPlatforms = (): (() => void) => {
	let isOpen = true;
	void (async () => {
		while (isOpen) {
			const programs = startPlatforms();
			await Promise.all(programs.map(({ exited }) => exited));
		}
	})();
	return () => {
		isOpen = false;
	};
};

/** What it says is shown: its errors are there. */
const xcodebuild = async (
	phone: string,
	action: string,
	environment: Record<string, string> = {},
): Promise<boolean> => {
	const command = [
		...["xcodebuild", "-quiet", action],
		...["-project", join(ROOT, "apps/ios/Freewheel.xcodeproj")],
		...["-scheme", "Freewheel", "-destination", `id=${phone}`],
		...["-derivedDataPath", join(ROOT, ".cache/ios-build")],
		...["-parallel-testing-enabled", "NO", "CODE_SIGNING_ALLOWED=NO"],
	];
	const program = Bun.spawn(command, {
		cwd: ROOT,
		stdout: "inherit",
		stderr: "inherit",
		env: { ...process.env, ...environment },
	});
	return (await program.exited) === 0;
};

let stopFilming = async () => {};
let closePlatforms = () => {};
const scenario = async (phone: string) => {
	const film = hasCamera ? await prepareCamera(options.camera ?? null) : null;
	await tellOfRecordings();
	await startServer(BOX);
	closePlatforms = keepPlatforms();
	startStudio();
	if (film !== null) {
		stopFilming = film();
	}
	const beganMs = Date.now();
	const isDone = await xcodebuild(phone, "test-without-building", {
		TEST_RUNNER_FREEWHEEL_SERVER: new URL(PAGE).host,
		TEST_RUNNER_FREEWHEEL_LANGUAGE: options.language,
		TEST_RUNNER_FREEWHEEL_PICTURES: PICTURES,
		TEST_RUNNER_FREEWHEEL_EVENT: event.name,
		TEST_RUNNER_FREEWHEEL_SCENE: second.name,
		TEST_RUNNER_FREEWHEEL_TEXT:
			options.language === "fr" ? "Pause au col" : "Coffee at the pass",
	});
	check("the app did all that was asked", isDone);

	const said = studioSaid(beganMs).map(({ what }) => what);
	const shows = (scene: string) => `output ${output.id} shows ${scene}`;
	const times = (what: string) => said.filter((one) => one === what).length;
	const kept: { outputs: ReadonlyArray<{ chosen: string }> } = await Bun.file(
		join(ROOT, ".cache/control-room/state.json"),
	).json();
	check(
		// Without a camera the waiting scene stays, and the choice is kept for its return.
		"the studio took the scene chosen",
		hasCamera
			? times(shows(second.id)) >= 1
			: kept.outputs.some(({ chosen }) => chosen === second.id),
	);
	check(
		"it hid the camera twice: from the live, and from another screen",
		times(shows(hidden)) === 2,
	);
	const lives = hasCamera ? 2 : 1;
	check(
		`${lives} live(s) ended by hand`,
		times("studio stopped") === lives && said.at(-1) !== "studio live",
	);
};

await run(["cargo", "build", "--quiet", "--release", "-p", "freewheel-studio"]);
await run([process.execPath, "run", "--filter", "@freewheel/web", "build"]);
prepare(showPath, options.media ?? null);
const phone = await makePhone();
try {
	const isBuilt = await xcodebuild(phone, "build-for-testing");
	check("the app builds", isBuilt);
	if (isBuilt) {
		check("the simulator installs it", await installApp(phone));
		await scenario(phone);
	}
} catch (error) {
	check(error instanceof Error ? error.message : String(error), false);
} finally {
	closePlatforms();
	await stopFilming();
	await stopAll();
	await Bun.$`xcrun simctl delete ${phone}`.nothrow().quiet();
}
note(failures === 0 ? "All good." : `${failures} checks failed.`);
process.exit(failures === 0 ? 0 : 1);
