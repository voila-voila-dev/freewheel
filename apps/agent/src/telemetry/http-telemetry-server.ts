import { NumbersTaken } from "@freewheel/domain/telemetry/errors/numbers-taken";
import { ServerUnavailable } from "@freewheel/domain/telemetry/errors/server-unavailable";
import { TelemetryServer } from "@freewheel/domain/telemetry/services/telemetry-server";
import { DeliveryReceipt } from "@freewheel/domain/telemetry/value-objects/points-delivery";
import { Effect, Layer, Schema } from "effect";

/** Past it, the links are taken for cut: the same is sent again, on a new connection. */
const ANSWER_WITHIN = "10 seconds";
const CONFLICT = 409;

const decodeReceipt = Schema.decodeUnknownEffect(DeliveryReceipt);

const unavailable = (reason: string) => new ServerUnavailable({ reason });

const send = (
	method: "POST" | "PUT",
	url: URL,
	body: unknown,
): Effect.Effect<{ status: number; text: string }, ServerUnavailable> =>
	Effect.tryPromise({
		try: async (signal) => {
			const response = await fetch(url, {
				method,
				headers: { "content-type": "application/json" },
				body: JSON.stringify(body),
				redirect: "error",
				signal,
			});
			return { status: response.status, text: await response.text() };
		},
		catch: (error) =>
			unavailable(error instanceof Error ? error.message : String(error)),
	}).pipe(
		Effect.timeoutOrElse({
			duration: ANSWER_WITHIN,
			orElse: () => Effect.fail(unavailable("no answer")),
		}),
	);

const refused = (status: number) =>
	Effect.fail(unavailable(`it answered ${status}`));

/** [`TelemetryServer`] over HTTP, inside the tunnel. */
export const httpTelemetryServer = (
	server: URL,
): Layer.Layer<TelemetryServer> =>
	Layer.succeed(TelemetryServer, {
		deliver: Effect.fnUntraced(function* (delivery) {
			const { status, text } = yield* send(
				"POST",
				new URL("/telemetry/points", server),
				delivery,
			);
			if (status === CONFLICT) {
				return yield* new NumbersTaken();
			}
			if (status !== 200) {
				return yield* refused(status);
			}
			return yield* Effect.try({
				try: (): unknown => JSON.parse(text),
				catch: () => unavailable("its receipt is unreadable"),
			}).pipe(
				Effect.flatMap(decodeReceipt),
				Effect.mapError(() => unavailable("its receipt is unreadable")),
			);
		}),
		report: Effect.fnUntraced(function* (boxStatus) {
			const { status } = yield* send(
				"PUT",
				new URL("/telemetry/status", server),
				boxStatus,
			);
			if (status !== 204) {
				yield* refused(status);
			}
		}),
	});
