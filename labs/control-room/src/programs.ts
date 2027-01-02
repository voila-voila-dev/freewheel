import {
	appendFileSync,
	chmodSync,
	closeSync,
	cpSync,
	mkdirSync,
	openSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { join } from "node:path";

export const ROOT = join(import.meta.dir, "../../..");
const FOLDER = join(ROOT, ".cache/control-room");
const CAMERA_CONTAINER = "freewheel-lab-camera";
const CALLS_AGAIN_AFTER_MS = 500;
const LAB_IMAGE = "freewheel-srtla-lab:latest";

const HOME = "127.0.0.1";
const SERVER_PORT = 7100;
const CAMERA_PORT = 7110;
const PASSPHRASE = "the-passphrase-of-the-lab";
const BOX_KEY = "3f2a9c01bb".padEnd(64, "0");
const PLATFORMS = [
	{ name: "YouTube", port: 7121 },
	{ name: "Twitch", port: 7122 },
] as const;

export const PAGE = `http://${HOME}:${SERVER_PORT}`;
/** Where the pictures of the page go. */
export const PICTURES = join(FOLDER, "pictures");

type Program = Bun.Subprocess;

const running = new Set<Program>();

/** Starts a program; what it says goes to `<name>.log`, one after the other when it is started again. */
const start = (
	name: string,
	command: ReadonlyArray<string>,
	environment: Record<string, string> = {},
): Program => {
	const log = openSync(join(FOLDER, `${name}.log`), "a");
	const program = Bun.spawn([...command], {
		cwd: ROOT,
		env: { ...process.env, ...environment },
		stdin: "ignore",
		stdout: log,
		stderr: log,
	});
	closeSync(log);
	running.add(program);
	void program.exited.then(() => running.delete(program));
	return program;
};

/** Ends a program as a power cut would. */
export const kill = async (program: Program): Promise<void> => {
	program.kill("SIGKILL");
	await program.exited;
};

export const stopAll = async (): Promise<void> => {
	await Promise.all([...running].map(kill));
};

for (const signal of ["SIGINT", "SIGTERM"] as const) {
	process.on(signal, () => void stopAll().then(() => process.exit(1)));
}

/** Runs a command to its end; it must succeed. */
export const run = async (command: ReadonlyArray<string>): Promise<void> => {
	const program = Bun.spawn([...command], {
		cwd: ROOT,
		stdout: "ignore",
		stderr: "inherit",
	});
	if ((await program.exited) !== 0) {
		throw new Error(`${command.join(" ")} failed`);
	}
};

/** An empty folder, with the show, a studio's configuration and what the server reads. */
export const prepare = (show: string, media: string | null): void => {
	rmSync(FOLDER, { recursive: true, force: true });
	for (const folder of [PICTURES, "names", "server", "media"]) {
		mkdirSync(join(folder === PICTURES ? folder : join(FOLDER, folder)), {
			recursive: true,
		});
	}
	cpSync(show, join(FOLDER, "show.json"));
	if (media !== null) {
		cpSync(media, join(FOLDER, "media"), { recursive: true });
	}
	const key = join(FOLDER, "key");
	writeFileSync(key, "lab-key\n");
	chmodSync(key, 0o600);
	const passphrase = join(FOLDER, "passphrase");
	writeFileSync(passphrase, `${PASSPHRASE}\n`);
	chmodSync(passphrase, 0o600);
	const { cameras, outputs } = JSON.parse(readFileSync(show, "utf8")) as {
		cameras: ReadonlyArray<{ inputs: ReadonlyArray<string> }>;
		outputs: ReadonlyArray<{ id: string }>;
	};
	const config = {
		version: 1,
		show: "show.json",
		media: "media",
		state: "state.json",
		control: "studio.sock",
		inputs: cameras
			.flatMap(({ inputs }) => inputs)
			.map((id, index) => ({
				id,
				// ffmpeg may call from a container.
				listen: `0.0.0.0:${CAMERA_PORT + index}`,
				passphraseFile: "passphrase",
			})),
		outputs: outputs.map(({ id }, index) => ({
			id,
			pictureBps: 6_000_000,
			soundBps: 160_000,
			platforms:
				index > 0
					? []
					: PLATFORMS.map(({ name, port }) => ({
							name,
							address: `rtmp://${HOME}:${port}/live`,
							keyFile: "key",
						})),
		})),
	};
	writeFileSync(join(FOLDER, "config.json"), JSON.stringify(config));
};

export const startStudio = (): Program =>
	start("studio", [
		join(ROOT, "target/release/freewheel-studio"),
		join(FOLDER, "config.json"),
	]);

/** The server; `box` is the address a box sends from. */
export const startServer = async (box: string): Promise<Program> => {
	writeFileSync(join(FOLDER, "boxes"), `${box} ${BOX_KEY}\n`);
	const program = start(
		"server",
		[process.execPath, join(ROOT, "apps/server/src/index.ts")],
		{
			FREEWHEEL_SERVER_ADDRESS: HOME,
			FREEWHEEL_SERVER_PORT: String(SERVER_PORT),
			FREEWHEEL_SERVER_DIR: join(FOLDER, "server"),
			FREEWHEEL_BOXES: join(FOLDER, "boxes"),
			FREEWHEEL_ARCHIVE_NAMES_DIR: join(FOLDER, "names"),
			// The owner's phone, unless this machine plays the box.
			FREEWHEEL_OWNER_ADDRESSES: box === HOME ? "10.9.0.3" : HOME,
			FREEWHEEL_STUDIO_SOCKET: join(FOLDER, "studio.sock"),
			FREEWHEEL_WEB_DIR: join(ROOT, "apps/web/dist"),
		},
	);
	while (program.exitCode === null) {
		try {
			await fetch(PAGE);
			return program;
		} catch {
			await Bun.sleep(50);
		}
	}
	throw new Error("the server does not start: see server.log");
};

/** What a box tells the server, before the live: some recordings, half of them safe. */
export const tellOfRecordings = async (): Promise<void> => {
	const server = await startServer(HOME);
	const upload = {
		connection: "connected",
		upload: "uploading",
		safe_recordings: 3,
		total_recordings: 5,
		safe_bytes: 18e9,
		total_bytes: 30e9,
		rate_bps: 12_800_000,
		remaining_s: 7500,
		recordings: [7.2e9, 6.1e9, 4.7e9, 8.3e9, 3.7e9].map((bytes, index) => ({
			id: null,
			name: `2026-12-${27 + index}.fwr`,
			bytes,
			safe_bytes: index < 3 ? bytes : 0,
			safe: index < 3,
			unreadable: false,
		})),
	};
	const response = await fetch(`${PAGE}/telemetry/status`, {
		method: "PUT",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ upload }),
	});
	await kill(server);
	if (!response.ok) {
		throw new Error(`the server answered ${response.status} to the box`);
	}
};

/** YouTube and Twitch: they take one stream, and end with it. */
export const startPlatforms = (): ReadonlyArray<Program> =>
	PLATFORMS.map(({ name, port }) =>
		start(name.toLowerCase(), [
			"ffmpeg",
			"-v",
			"error",
			"-listen",
			"1",
			"-i",
			`rtmp://${HOME}:${port}/live/lab-key`,
			"-c",
			"copy",
			"-f",
			"null",
			"-",
		]),
	);

/** A video to play again and again, or ffmpeg's own test picture: made once, sent as it is. */
const cameraFile = async (video: string | null): Promise<void> => {
	const picture =
		video === null
			? ["-f", "lavfi", "-i", "testsrc2=size=1920x1080:rate=30"]
			: ["-stream_loop", "-1", "-i", video];
	await run(
		[
			["ffmpeg", "-v", "error", ...picture],
			["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000"],
			["-map", "0:v", "-map", "1:a", "-t", "12"],
			["-vf", "scale=1920:1080,fps=30,format=yuv420p"],
			["-c:v", "libx264", "-preset", "veryfast", "-b:v", "3M", "-g", "30"],
			["-bf", "0", "-c:a", "aac", "-b:a", "128k", "-f", "mpegts"],
			[join(FOLDER, "camera.ts")],
		].flat(),
	);
};

/** Films, once called, until what it returns is called. Like a box, it calls the studio again when cut. */
export const prepareCamera = async (
	video: string | null,
): Promise<() => () => Promise<void>> => {
	await cameraFile(video);
	const protocols = await Bun.$`ffmpeg -v quiet -protocols`.quiet().text();
	const speaksSrt = /^ *srt$/m.test(protocols);
	const send = (file: string, host: string) => [
		...["-v", "error", "-re", "-stream_loop", "-1", "-i", file],
		...["-c", "copy", "-f", "mpegts"],
		`srt://${host}:${CAMERA_PORT}?mode=caller&pkt_size=1316&latency=500000&passphrase=${PASSPHRASE}`,
	];
	const call = () =>
		speaksSrt
			? start("camera", ["ffmpeg", ...send(join(FOLDER, "camera.ts"), HOME)])
			: // Homebrew's does not: the lab's image (labs/srtla-capture) stands in.
				start("camera", [
					...["docker", "run", "--rm", "--name", CAMERA_CONTAINER],
					...["-v", `${FOLDER}:/lab:ro`, "--entrypoint", "ffmpeg", LAB_IMAGE],
					...send("/lab/camera.ts", "host.docker.internal"),
				]);
	return () => {
		let isFilming = true;
		let caller: Program;
		const filming = (async () => {
			while (isFilming) {
				caller = call();
				await caller.exited;
				await Bun.sleep(CALLS_AGAIN_AFTER_MS);
			}
		})();
		return async () => {
			isFilming = false;
			await kill(caller);
			if (!speaksSrt) {
				await Bun.$`docker rm -f ${CAMERA_CONTAINER}`.nothrow().quiet();
			}
			await filming;
		};
	};
};

/** The studio's log since `sinceMs`: when, in milliseconds since 1970, and what. */
export const studioSaid = (
	sinceMs: number,
): ReadonlyArray<{ readonly atMs: number; readonly what: string }> =>
	readFileSync(join(FOLDER, "studio.log"), "utf8")
		.split("\n")
		.flatMap((line) => {
			const [, us, what] = /^(\d{16}) (.*)$/.exec(line) ?? [];
			return us === undefined || what === undefined
				? []
				: [{ atMs: Number(us) / 1000, what }];
		})
		.filter(({ atMs }) => atMs >= sinceMs);

/** Waits until the studio says `what`, after `sinceMs`: when it did. */
export const untilStudioSays = async (
	what: string,
	sinceMs: number,
	withinMs = 10_000,
): Promise<number> => {
	const end = Date.now() + withinMs;
	while (Date.now() < end) {
		const line = studioSaid(sinceMs).find((one) => one.what === what);
		if (line !== undefined) {
			return line.atMs;
		}
		await Bun.sleep(5);
	}
	throw new Error(`the studio never said "${what}"`);
};

export const note = (text: string): void => {
	console.log(text);
	appendFileSync(join(FOLDER, "report.txt"), `${text}\n`);
};
