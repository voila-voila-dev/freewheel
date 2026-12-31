import { Show } from "@freewheel/domain/studio/value-objects/show";
import { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { Effect, Schema } from "effect";
import { frameReader } from "#studio/frames.ts";

/** The studio says something every second at least. */
const SILENT_AFTER_MS = 5000;

const Answer = Schema.Struct({
	answer: Schema.Number,
	refused: Schema.NullOr(Schema.String),
});
const decodeMessage = Schema.decodeUnknownSync(
	Schema.Union([Schema.Struct({ show: Show }), StudioNews, Answer]),
);

/** What is done with what the studio says. */
export interface StudioListener {
	/** Connected: `send` until the connection ends; `false` when it could not. */
	readonly connected: (send: (frame: Uint8Array) => boolean) => void;
	readonly show: (show: Show) => void;
	readonly news: (news: StudioNews) => void;
	readonly answer: (number: number, refused: string | null) => void;
	readonly preview: (name: string, jpeg: Uint8Array<ArrayBuffer>) => void;
}

const hear = (listener: StudioListener, json: unknown) => {
	const message = decodeMessage(json);
	if ("show" in message) {
		listener.show(message.show);
	} else if ("state" in message) {
		listener.news(message);
	} else {
		listener.answer(message.answer, message.refused);
	}
};

/** One connection to the studio's socket, until it ends: the reason, in plain words. */
export const listenToStudio = (
	path: string,
	listener: StudioListener,
): Effect.Effect<string> =>
	Effect.callback<string>((resume) => {
		const read = frameReader();
		let end = () => {};
		let isOver = false;
		let silence: ReturnType<typeof setTimeout> | undefined;
		const over = (reason: string) => {
			if (!isOver) {
				isOver = true;
				clearTimeout(silence);
				end();
				resume(Effect.succeed(reason));
			}
		};
		const heard = () => {
			clearTimeout(silence);
			silence = setTimeout(() => over("it says nothing"), SILENT_AFTER_MS);
		};
		heard();
		Bun.connect({
			unix: path,
			socket: {
				open: (socket) => {
					end = () => socket.terminate();
					if (isOver) {
						end();
						return;
					}
					// Requests are short: one that does not leave whole means the studio takes nothing any more.
					listener.connected((frame) => {
						const left = !isOver && socket.write(frame) === frame.length;
						if (!left) {
							over("it takes nothing");
						}
						return left;
					});
				},
				data: (_, piece) => {
					heard();
					try {
						for (const frame of read(piece)) {
							if (frame.kind === "preview") {
								listener.preview(frame.name, frame.jpeg);
							} else {
								hear(listener, frame.json);
							}
						}
					} catch (error) {
						over(`it says what cannot be read: ${error}`);
					}
				},
				close: () => over("it left"),
				error: (_, error) => over(error.message),
			},
		}).catch((error: Error) => over(error.message));
		return Effect.sync(() => over("no longer wanted"));
	});
