import { afterEach, describe, expect, it } from "bun:test";
import { TelemetryServer } from "@freewheel/domain/telemetry/services/telemetry-server";
import { PointsDelivery } from "@freewheel/domain/telemetry/value-objects/points-delivery";
import { Effect, Schema } from "effect";
import { httpTelemetryServer } from "#telemetry/http-telemetry-server.ts";

const outbox = "a".repeat(32);
const delivery = Schema.decodeUnknownSync(PointsDelivery)({
	outbox,
	entries: [{ seq: 7, item: { atMs: 1, kind: "power", data: { watts: 4 } } }],
});

let server: Bun.Server<undefined> | undefined;
afterEach(() => server?.stop(true));

const answering = (
	answer: (request: Request) => Response | Promise<Response>,
) => {
	server = Bun.serve({ hostname: "127.0.0.1", port: 0, fetch: answer });
	const layer = httpTelemetryServer(server.url);
	return TelemetryServer.pipe(
		Effect.flatMap((service) => service.deliver(delivery)),
		Effect.provide(layer),
		Effect.result,
		Effect.runPromise,
	);
};

describe("httpTelemetryServer", () => {
	it("sends the delivery and reads the receipt", async () => {
		let got: unknown;
		const result = await answering(async (request) => {
			got = await request.json();
			return Response.json({ outbox, acknowledgedSeq: 7 });
		});
		expect<unknown>(got).toEqual(delivery);
		expect(result).toMatchObject({ success: { acknowledgedSeq: 7 } });
	});

	it.each([
		() => new Response("<html>Welcome to the hotel's Wi-Fi</html>"),
		() => Response.json({ outbox }),
		() => new Response(null, { status: 503 }),
		() => new Response(null, { status: 400 }),
		() => Response.redirect("http://127.0.0.1:1/", 307),
	])("takes nothing else for a receipt (%#)", async (answer) => {
		const result = await answering(answer);
		expect(result).toMatchObject({ failure: { _tag: "ServerUnavailable" } });
	});

	it("tells that its numbers are taken", async () => {
		const result = await answering(() => new Response(null, { status: 409 }));
		expect(result).toMatchObject({ failure: { _tag: "NumbersTaken" } });
	});
});
