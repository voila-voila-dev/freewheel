import { RoomUpdate } from "@freewheel/domain/studio/value-objects/room-update";
import type { StudioCommand } from "@freewheel/domain/studio/value-objects/studio-command";
import { Schema } from "effect";

/** The server says something every 5 s at least. */
const SILENT_AFTER_MS = 8000;
const CALL_AGAIN_AFTER_MS = 1000;
/** Longer than the server waits for the studio. */
const ANSWER_WITHIN_MS = 5000;

const decodeUpdate = Schema.decodeUnknownSync(
	Schema.fromJsonString(RoomUpdate),
);
const decodeRefusal = Schema.decodeUnknownSync(
	Schema.Struct({ reason: Schema.String }),
);

export type CommandResult =
	| { readonly kind: "done" }
	| { readonly kind: "refused"; readonly reason: string }
	/** It may have been done or not. */
	| { readonly kind: "notHeard" };

export interface Preview {
	readonly number: number;
	readonly picture: Blob;
}

/** The server, as the page sees it. */
export interface RoomLink {
	/** Until the function it returns is called. `lost` is called at each loss; it calls again by itself. */
	readonly listen: (listener: {
		readonly update: (update: RoomUpdate) => void;
		readonly lost: () => void;
	}) => () => void;
	readonly ask: (command: StudioCommand) => Promise<CommandResult>;
	/** The first preview after a number; `null` when none comes soon. It fails without a server. */
	readonly preview: (
		name: string,
		after: number,
		signal: AbortSignal,
	) => Promise<Preview | null>;
}

const listen: RoomLink["listen"] = ({ update, lost }) => {
	let source: EventSource | undefined;
	let timer: ReturnType<typeof setTimeout> | undefined;
	const callAgain = () => {
		source?.close();
		clearTimeout(timer);
		lost();
		timer = setTimeout(call, CALL_AGAIN_AFTER_MS);
	};
	const heard = () => {
		clearTimeout(timer);
		timer = setTimeout(callAgain, SILENT_AFTER_MS);
	};
	const call = () => {
		// A new one each time: a browser never calls again after some errors, nor on a link that died silently.
		source = new EventSource("/control/updates");
		source.onmessage = ({ data }) => {
			heard();
			update(decodeUpdate(data));
		};
		source.onerror = callAgain;
		heard();
	};
	call();
	return () => {
		clearTimeout(timer);
		source?.close();
	};
};

const ask: RoomLink["ask"] = async (command) => {
	try {
		const response = await fetch("/control/commands", {
			method: "POST",
			headers: { "content-type": "application/json" },
			body: JSON.stringify(command),
			signal: AbortSignal.timeout(ANSWER_WITHIN_MS),
		});
		if (response.ok) {
			return { kind: "done" };
		}
		if (response.status === 409) {
			const { reason } = decodeRefusal(await response.json());
			return { kind: "refused", reason };
		}
	} catch {
		// No server, or no answer in time.
	}
	return { kind: "notHeard" };
};

const preview: RoomLink["preview"] = async (name, after, signal) => {
	const response = await fetch(`/control/previews/${name}?after=${after}`, {
		signal,
	});
	if (response.status === 204) {
		return null;
	}
	if (!response.ok) {
		throw new Error(`the server answered ${response.status}`);
	}
	return {
		number: Number(response.headers.get("x-preview")),
		picture: await response.blob(),
	};
};

/** The server the page came from. */
export const httpRoomLink: RoomLink = { listen, ask, preview };
