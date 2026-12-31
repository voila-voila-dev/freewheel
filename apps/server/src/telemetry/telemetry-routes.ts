import type { StoreFailed } from "@freewheel/domain/telemetry/errors/store-failed";
import type { BoxId } from "@freewheel/domain/telemetry/value-objects/box-id";
import { BoxStatus } from "@freewheel/domain/telemetry/value-objects/box-status";
import { PointsDelivery } from "@freewheel/domain/telemetry/value-objects/points-delivery";
import { Effect, Layer, Option, Schema } from "effect";
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http";
import type { BoxAddresses } from "#telemetry/box-addresses.ts";
import { TelemetryStore } from "#telemetry/telemetry-store.ts";

const decodeBoxStatus = Schema.decodeUnknownEffect(BoxStatus);

const answer = (status: number) =>
	Effect.succeed(HttpServerResponse.empty({ status }));

/** What a box sends, by the address it sends from. */
export const telemetryRoutes = (
	boxes: BoxAddresses,
	writeUploadStatus: (
		box: BoxId,
		upload: string,
	) => Effect.Effect<void, StoreFailed>,
) => {
	/** Runs `handle` for the box that asks; any other machine gets 403. */
	const fromABox = <E, R>(
		handle: (
			box: BoxId,
		) => Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>,
	) =>
		Effect.gen(function* () {
			const request = yield* HttpServerRequest.HttpServerRequest;
			const box = boxes.get(Option.getOrElse(request.remoteAddress, () => ""));
			return yield* box === undefined ? answer(403) : handle(box);
		});

	// Never the reason in the log: it may quote a position.
	const whenRefused = {
		SchemaError: () =>
			Effect.logWarning("a box sent what cannot be read").pipe(
				Effect.andThen(answer(400)),
			),
		HttpServerError: () => answer(400),
		StoreFailed: ({ reason }: StoreFailed) =>
			Effect.logError(`cannot keep what a box sent: ${reason}`).pipe(
				Effect.andThen(answer(503)),
			),
	};

	/** 200 and the receipt once every point is on the disk; 409 if other points have their numbers. */
	const points = HttpRouter.add(
		"POST",
		"/telemetry/points",
		fromABox((box) =>
			Effect.gen(function* () {
				const delivery =
					yield* HttpServerRequest.schemaBodyJson(PointsDelivery);
				const store = yield* TelemetryStore;
				return HttpServerResponse.jsonUnsafe(
					yield* store.keepPoints(box, delivery),
				);
			}).pipe(
				Effect.catchTags({
					...whenRefused,
					NumbersTaken: () =>
						Effect.logWarning(
							`box ${box} gave other points the same numbers`,
						).pipe(Effect.andThen(answer(409))),
				}),
			),
		),
	);

	const status = HttpRouter.add(
		"PUT",
		"/telemetry/status",
		fromABox((box) =>
			Effect.gen(function* () {
				const request = yield* HttpServerRequest.HttpServerRequest;
				const status = yield* request.json;
				yield* decodeBoxStatus(status);
				// As it came: what a newer box adds to it is kept.
				const { upload } = status as BoxStatus;
				const text = upload === null ? null : JSON.stringify(upload);
				// The last names known stay when nothing uploads any more.
				if (text !== null) {
					yield* writeUploadStatus(box, text);
				}
				const store = yield* TelemetryStore;
				yield* store.keepUpload(box, text);
				return HttpServerResponse.empty({ status: 204 });
			}).pipe(Effect.catchTags(whenRefused)),
		),
	);

	return Layer.mergeAll(points, status);
};
