import { Schema } from "effect";

/**
 * A box, by the public key of its transport (64 hexadecimal digits), as in the names of the recordings' folders.
 * `plaintext` stands for a box without a key, in the labs.
 */
export const BoxId = Schema.String.check(
	Schema.isPattern(/^([0-9a-f]{64}|plaintext)$/),
).pipe(Schema.brand("BoxId"));

export type BoxId = typeof BoxId.Type;
