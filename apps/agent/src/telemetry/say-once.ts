import { Effect } from "effect";

/**
 * Logs what goes wrong when it starts, when it changes and when it is over, not at each try: hours without a network
 * are one line.
 */
export const sayOnce = (what: string) => {
	let said: string | null = null;
	return {
		failed: (reason: string) => {
			if (said === reason) {
				return Effect.void;
			}
			said = reason;
			return Effect.logWarning(`${what}: ${reason}; tried again`);
		},
		worked: Effect.suspend(() => {
			if (said === null) {
				return Effect.void;
			}
			said = null;
			return Effect.logInfo(`${what}: works again`);
		}),
	};
};
