import { TelemetryOutbox } from "@freewheel/domain/telemetry/services/telemetry-outbox";
import { MeasuredPoint } from "@freewheel/domain/telemetry/value-objects/telemetry-point";
import { Effect, Schema } from "effect";
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http";

/** Points of one batch, at most. */
const MOST_POINTS = 1000;

/** The name its sender gives a batch, a new one for each, a UUID for instance. */
const BatchId = Schema.String.check(Schema.isPattern(/^[A-Za-z0-9-]{8,64}$/));

const Batch = Schema.Struct({
	points: Schema.Array(MeasuredPoint).check(Schema.isMaxLength(MOST_POINTS)),
});

/**
 * `PUT /telemetry/batches/<id>`: how a program of the box gives points to keep. 204 once they are on the disk;
 * without that answer it puts the same batch again, under the same id, and it counts once.
 */
export const batchRoutes = HttpRouter.add(
	"PUT",
	"/telemetry/batches/:id",
	Effect.gen(function* () {
		const { id } = yield* HttpRouter.schemaPathParams(
			Schema.Struct({ id: BatchId }),
		);
		const { points } = yield* HttpServerRequest.schemaBodyJson(Batch);
		const outbox = yield* TelemetryOutbox;
		yield* outbox.keep(id, points);
		return HttpServerResponse.empty({ status: 204 });
	}).pipe(
		// Never the reason in the log: it may quote a position.
		Effect.catchTags({
			SchemaError: () =>
				Effect.succeed(
					HttpServerResponse.text("this is not a batch of points", {
						status: 400,
					}),
				),
			HttpServerError: () =>
				Effect.succeed(HttpServerResponse.empty({ status: 400 })),
			StoreFailed: ({ reason }) =>
				Effect.logError(`cannot keep points: ${reason}`).pipe(
					Effect.as(HttpServerResponse.empty({ status: 503 })),
				),
		}),
	),
);
