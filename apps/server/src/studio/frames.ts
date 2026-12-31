const JSON_FRAME = "j".charCodeAt(0);
const PREVIEW_FRAME = "p".charCodeAt(0);
const HEAD_BYTES = 5;
/** Far more than a show with all its scenes. */
const LONGEST_FRAME_BYTES = 16 * 1024 * 1024;

/** One message of the studio (`docs/technical/protocol/studio-control.md`). */
export type StudioFrame =
	| { readonly kind: "json"; readonly json: unknown }
	| {
			readonly kind: "preview";
			/** `outputs/<id>` or `cameras/<id>` */
			readonly name: string;
			readonly jpeg: Uint8Array<ArrayBuffer>;
	  };

/** A request, as it travels to the studio. */
export const requestFrame = (request: unknown): Uint8Array<ArrayBuffer> => {
	const text = new TextEncoder().encode(JSON.stringify(request));
	const frame = new Uint8Array(HEAD_BYTES + text.length);
	frame[0] = JSON_FRAME;
	new DataView(frame.buffer).setUint32(1, text.length);
	frame.set(text, HEAD_BYTES);
	return frame;
};

const read = (kind: number, payload: Uint8Array<ArrayBuffer>): StudioFrame => {
	if (kind === JSON_FRAME) {
		return {
			kind: "json",
			json: JSON.parse(new TextDecoder().decode(payload)),
		};
	}
	const start = 1 + (payload[0] ?? 0);
	return {
		kind: "preview",
		name: new TextDecoder().decode(payload.subarray(1, start)),
		jpeg: payload.slice(start),
	};
};

/**
 * Puts the studio's messages together again from the pieces they arrive in. It throws when they are not its messages:
 * the connection is then of no more use.
 */
export const frameReader = () => {
	let held = new Uint8Array(0);
	return (piece: Uint8Array): ReadonlyArray<StudioFrame> => {
		const bytes = new Uint8Array(held.length + piece.length);
		bytes.set(held);
		bytes.set(piece, held.length);
		const view = new DataView(bytes.buffer);
		const frames: Array<StudioFrame> = [];
		let at = 0;
		while (bytes.length - at >= HEAD_BYTES) {
			const kind = view.getUint8(at);
			const length = view.getUint32(at + 1);
			if (
				(kind !== JSON_FRAME && kind !== PREVIEW_FRAME) ||
				length > LONGEST_FRAME_BYTES
			) {
				throw new Error("not a message of the studio");
			}
			const end = at + HEAD_BYTES + length;
			if (end > bytes.length) {
				break;
			}
			frames.push(read(kind, bytes.subarray(at + HEAD_BYTES, end)));
			at = end;
		}
		held = bytes.slice(at);
		return frames;
	};
};
