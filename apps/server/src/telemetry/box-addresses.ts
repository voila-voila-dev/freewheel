import { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import { BoxId } from "@freewheel/domain/telemetry/value-objects/box-id";
import { Schema } from "effect";

const Line = Schema.Tuple([PrivateAddress, BoxId]);
const decodeLine = Schema.decodeUnknownSync(Line);

/**
 * Which box is behind each address of the tunnel. WireGuard lets a peer send from its own address only: the address
 * proves the box.
 */
export type BoxAddresses = ReadonlyMap<string, BoxId>;

/** Reads `<address in the tunnel> <box public key>` lines; empty ones and `#` comments are allowed. */
export const parseBoxAddresses = (text: string): BoxAddresses => {
	const boxes = new Map<string, BoxId>();
	for (const [index, line] of text.split("\n").entries()) {
		const words = line.replace(/#.*/, "").trim().split(/\s+/).filter(Boolean);
		if (words.length === 0) {
			continue;
		}
		let address: PrivateAddress;
		let box: BoxId;
		try {
			[address, box] = decodeLine(words);
		} catch {
			throw new Error(
				`line ${index + 1}: expected an address of the tunnel and a box's public key`,
			);
		}
		if (boxes.has(address)) {
			throw new Error(`line ${index + 1}: ${address} is there twice`);
		}
		boxes.set(address, box);
	}
	return boxes;
};
