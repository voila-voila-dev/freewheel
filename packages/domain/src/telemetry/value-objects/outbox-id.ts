import { Schema } from "effect";

/**
 * Which outbox a sequence number belongs to, drawn when the outbox is made. A box whose disk is replaced starts at
 * 0 again: without it, the server would take its new points for old ones.
 */
export const OutboxId = Schema.String.check(
	Schema.isPattern(/^[0-9a-f]{32}$/),
).pipe(Schema.brand("OutboxId"));

export type OutboxId = typeof OutboxId.Type;
