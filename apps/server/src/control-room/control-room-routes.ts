import { StudioCommand } from "@freewheel/domain/studio/value-objects/studio-command";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import { Effect, Layer, Option, Schema, Stream } from "effect";
import {
	HttpRouter,
	HttpServerRequest,
	HttpServerResponse,
	HttpStaticServer,
} from "effect/http";
import { roomUpdates } from "#control-room/room-updates.ts";
import { isWelcome, type RoomVisitors } from "#control-room/room-visitors.ts";
import { StudioControl } from "#studio/studio-control.ts";

/** Nothing from elsewhere, nothing shown elsewhere. */
const HEADERS = {
	"content-security-policy":
		"default-src 'self'; img-src 'self' blob:; frame-ancestors 'none'",
	"cross-origin-resource-policy": "same-origin",
	"referrer-policy": "no-referrer",
	"x-content-type-options": "nosniff",
};
const NEVER_KEPT = { "cache-control": "no-store" };

const PreviewRequest = Schema.Struct({
	of: Schema.Literals(["outputs", "cameras"]),
	id: Schema.String,
	after: Schema.optionalKey(Schema.FiniteFromString),
});

const answer = (status: number) =>
	Effect.succeed(HttpServerResponse.empty({ status }));

const routes = (
	studio: StudioControl["Service"],
	visitors: RoomVisitors,
	webDirectory: string,
	readServer: () => ServerNews,
) => {
	const forVisitors = <E, R>(
		handle: Effect.Effect<HttpServerResponse.HttpServerResponse, E, R>,
	) =>
		Effect.gen(function* () {
			const request = yield* HttpServerRequest.HttpServerRequest;
			const response = yield* isWelcome(visitors, request)
				? handle
				: answer(403);
			return HttpServerResponse.setHeaders(response, HEADERS);
		});

	const page = Layer.unwrap(
		HttpStaticServer.make({ root: webDirectory, spa: true }).pipe(
			Effect.map((files) => HttpRouter.add("GET", "/*", forVisitors(files))),
		),
	);

	/** Server-sent events, a [`RoomUpdate`] each: a browser calls again by itself. */
	const updates = HttpRouter.add(
		"GET",
		"/control/updates",
		forVisitors(
			Effect.gen(function* () {
				const lines = roomUpdates(studio.views, readServer).pipe(
					Stream.map((update) => `data: ${JSON.stringify(update)}\n\n`),
					Stream.encodeText,
				);
				return HttpServerResponse.stream(lines, {
					contentType: "text/event-stream",
					headers: NEVER_KEPT,
				});
			}),
		),
	);

	/** 204 once the studio did it, 409 and its reason when it refuses, 503 when it does not answer. */
	const commands = HttpRouter.add(
		"POST",
		"/control/commands",
		forVisitors(
			Effect.gen(function* () {
				const command = yield* HttpServerRequest.schemaBodyJson(StudioCommand);
				yield* studio.ask(command);
				return HttpServerResponse.empty({ status: 204 });
			}).pipe(
				Effect.catchTags({
					SchemaError: () => answer(400),
					HttpServerError: () => answer(400),
					StudioRefused: ({ reason }) =>
						Effect.succeed(
							HttpServerResponse.jsonUnsafe({ reason }, { status: 409 }),
						),
					StudioUnavailable: () => answer(503),
				}),
			),
		),
	);

	/** The first preview after the number `after`, whose own is in `x-preview`; 204 when none comes soon. */
	const previews = HttpRouter.add(
		"GET",
		"/control/previews/:of/:id",
		forVisitors(
			Effect.gen(function* () {
				const {
					of,
					id,
					after = 0,
				} = yield* HttpRouter.schemaParams(PreviewRequest);
				return Option.match(yield* studio.preview(`${of}/${id}`, after), {
					onNone: () =>
						HttpServerResponse.empty({ status: 204, headers: NEVER_KEPT }),
					onSome: ({ number, jpeg }) =>
						HttpServerResponse.uint8Array(jpeg, {
							contentType: "image/jpeg",
							headers: { ...NEVER_KEPT, "x-preview": String(number) },
						}),
				});
			}).pipe(Effect.catchTag("SchemaError", () => answer(400))),
		),
	);

	return Layer.mergeAll(page, updates, commands, previews);
};

/** The control room: its page, at `webDirectory`, and what it needs. For its visitors only. */
export const controlRoomRoutes = (
	visitors: RoomVisitors,
	webDirectory: string,
	readServer: () => ServerNews,
) =>
	Layer.unwrap(
		StudioControl.use((studio) =>
			Effect.succeed(routes(studio, visitors, webDirectory, readServer)),
		),
	);
