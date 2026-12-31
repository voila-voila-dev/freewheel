import { StoreFailed } from "@freewheel/domain/telemetry/errors/store-failed";
import { Effect } from "effect";

/** Runs `use` on a database; what it throws is a [`StoreFailed`]. */
export const tryStore = <A>(use: () => A): Effect.Effect<A, StoreFailed> =>
	Effect.try({
		try: use,
		catch: (error) =>
			new StoreFailed({
				reason: error instanceof Error ? error.message : String(error),
			}),
	});
