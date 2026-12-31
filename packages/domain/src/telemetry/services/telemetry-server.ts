import { Context, type Effect } from "effect";
import type { NumbersTaken } from "#telemetry/errors/numbers-taken.ts";
import type { ServerUnavailable } from "#telemetry/errors/server-unavailable.ts";
import type { BoxStatus } from "#telemetry/value-objects/box-status.ts";
import type {
	DeliveryReceipt,
	PointsDelivery,
} from "#telemetry/value-objects/points-delivery.ts";

/** The server, as the box sees it. */
export class TelemetryServer extends Context.Service<
	TelemetryServer,
	{
		readonly deliver: (
			delivery: PointsDelivery,
		) => Effect.Effect<DeliveryReceipt, ServerUnavailable | NumbersTaken>;
		readonly report: (
			status: BoxStatus,
		) => Effect.Effect<void, ServerUnavailable>;
	}
>()("@freewheel/domain/telemetry/TelemetryServer") {}
