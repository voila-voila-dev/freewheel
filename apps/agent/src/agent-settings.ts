import { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import { Config, Effect, Schema } from "effect";

const isPrivate = Schema.is(PrivateAddress);

/** `http://<address in the tunnel>:<port>`. */
const ServerUrl = Schema.String.check(
	Schema.makeFilter((text) => {
		const url = URL.parse(text);
		return (
			(url?.protocol === "http:" &&
				isPrivate(url.hostname.replace(/^\[|\]$/g, ""))) ||
			"must be http:// and an address of the tunnel (a private one)"
		);
	}),
);

/** What the environment says. */
export const agentSettings = Effect.gen(function* () {
	return yield* Config.all({
		/** The server, inside the tunnel. */
		serverUrl: Config.schema(ServerUrl, "FREEWHEEL_SERVER_URL"),
		/** Where the points wait: on the disk, not in memory. */
		directory: Config.NonEmptyString("FREEWHEEL_AGENT_DIR"),
		/** Where the box's programs give their points. */
		socket: Config.NonEmptyString("FREEWHEEL_AGENT_SOCKET"),
		/** What `freewheel-sender` writes under the same name; empty: nothing is said of the recordings. */
		uploadStatus: Config.String("FREEWHEEL_UPLOAD_STATUS").pipe(
			Config.withDefault(""),
		),
		pointsPeriodSeconds: Config.Finite("FREEWHEEL_POINTS_PERIOD_S").pipe(
			Config.withDefault(5),
		),
		statusPeriodSeconds: Config.Finite("FREEWHEEL_STATUS_PERIOD_S").pipe(
			Config.withDefault(10),
		),
	});
});
