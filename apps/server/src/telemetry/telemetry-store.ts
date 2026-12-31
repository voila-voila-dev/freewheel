import type { NumbersTaken } from "@freewheel/domain/telemetry/errors/numbers-taken";
import type { StoreFailed } from "@freewheel/domain/telemetry/errors/store-failed";
import type { BoxId } from "@freewheel/domain/telemetry/value-objects/box-id";
import type {
	DeliveryReceipt,
	PointsDelivery,
} from "@freewheel/domain/telemetry/value-objects/points-delivery";
import { Context, type Effect } from "effect";

/** What the server keeps of the boxes. Whatever succeeds here is on the disk. */
export class TelemetryStore extends Context.Service<
	TelemetryStore,
	{
		/** Keeps the points of `box`, each once however often it comes: all of them, or none. */
		readonly keepPoints: (
			box: BoxId,
			delivery: PointsDelivery,
		) => Effect.Effect<DeliveryReceipt, StoreFailed | NumbersTaken>;
		/** Keeps what `box` last said of its uploads, as JSON; `null` when nothing uploads. */
		readonly keepUpload: (
			box: BoxId,
			upload: string | null,
		) => Effect.Effect<void, StoreFailed>;
	}
>()("@freewheel/server/telemetry/TelemetryStore") {}
