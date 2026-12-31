import { deliverPoints } from "@freewheel/domain/telemetry/use-cases/deliver-points";
import { type Duration, Effect } from "effect";
import { sayOnce } from "#telemetry/say-once.ts";

const reasonOf = (error: { _tag: string; reason?: string }) =>
	error.reason ?? error._tag;

/** Sends what the outbox holds every `period`, whatever happens to the network or the server. */
export const keepDelivering = (period: Duration.Input) =>
	Effect.suspend(() => {
		const say = sayOnce("sending the points");
		return deliverPoints().pipe(
			Effect.andThen(say.worked),
			Effect.catch((error) => say.failed(reasonOf(error))),
			Effect.andThen(Effect.sleep(period)),
			Effect.forever,
		);
	});
