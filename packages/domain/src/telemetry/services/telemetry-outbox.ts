import { Context, type Effect } from "effect";
import type { StoreFailed } from "#telemetry/errors/store-failed.ts";
import type {
	DeliveryReceipt,
	PointsDelivery,
} from "#telemetry/value-objects/points-delivery.ts";
import type { TelemetryPoint } from "#telemetry/value-objects/telemetry-point.ts";

/** The points the box keeps until the server has them. Whatever succeeds here is on the disk. */
export class TelemetryOutbox extends Context.Service<
	TelemetryOutbox,
	{
		/** Keeps `points`; a `batch` kept before is not kept twice. */
		readonly keep: (
			batch: string,
			points: ReadonlyArray<TelemetryPoint>,
		) => Effect.Effect<void, StoreFailed>;
		/** The oldest points to send, `null` when there are none. */
		readonly nextDelivery: Effect.Effect<PointsDelivery | null, StoreFailed>;
		/** Lets go what the server has. */
		readonly acknowledge: (
			receipt: DeliveryReceipt,
		) => Effect.Effect<void, StoreFailed>;
		/** Takes a new name: every point still here is sent under it. */
		readonly rename: Effect.Effect<void, StoreFailed>;
	}
>()("@freewheel/domain/telemetry/TelemetryOutbox") {}
