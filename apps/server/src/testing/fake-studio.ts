import { rmSync } from "node:fs";
import { createServer, type Socket } from "node:net";
import { frameReader, requestFrame } from "#studio/frames.ts";

const FIXTURES = new URL(
	"../../../../packages/domain/fixtures/",
	import.meta.url,
);
const PREVIEW = "p".charCodeAt(0);

const fixture = (name: string) => Bun.file(new URL(name, FIXTURES)).json();

/** A studio's socket, for tests: it says what it is told to and remembers what it is asked. */
export const fakeStudio = async (path: string) => {
	const show: unknown = await fixture("show-match.json");
	const news: { state: Record<string, unknown>; figures: unknown } =
		await fixture("studio-news.json");
	const callers = new Set<Socket>();
	const tellAll = (frame: Uint8Array) => {
		for (const caller of callers) caller.write(frame);
	};
	const hear = (
		caller: Socket,
		request: { number?: number; ask?: unknown },
	) => {
		if (request.number === undefined) {
			studio.watches += 1;
			return;
		}
		studio.asked.push(request.ask);
		if (studio.refused !== undefined) {
			const answer = { answer: request.number, refused: studio.refused };
			caller.write(requestFrame(answer));
		}
	};
	const server = createServer((caller) => {
		const read = frameReader();
		callers.add(caller);
		caller.on("close", () => callers.delete(caller));
		caller.on("error", () => caller.destroy());
		caller.on("data", (piece: Buffer) => {
			for (const frame of read(piece)) {
				if (frame.kind === "json") hear(caller, frame.json as object);
			}
		});
		caller.write(requestFrame({ show }));
		caller.write(requestFrame(news));
	});
	const studio = {
		news,
		asked: [] as Array<unknown>,
		watches: 0,
		/** Why it refuses, `null` when it obeys, `undefined` when it does not answer. */
		refused: null as string | null | undefined,
		tell: (message: unknown) => tellAll(requestFrame(message)),
		preview: (name: string, jpeg: ReadonlyArray<number>) => {
			const text = new TextEncoder().encode(name);
			const payload = [text.length, ...text, ...jpeg];
			tellAll(Uint8Array.from([PREVIEW, 0, 0, 0, payload.length, ...payload]));
		},
		stop: () => {
			server.close();
			for (const caller of callers) caller.destroy();
			rmSync(path, { force: true });
		},
	};
	await new Promise<void>((listening) => {
		server.listen(path, listening);
	});
	return studio;
};
