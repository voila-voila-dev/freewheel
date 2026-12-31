import type { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import { Effect, Layer, Option } from "effect";
import { controlRoomRoutes } from "#control-room/control-room-routes.ts";
import { hostOf } from "#control-room/room-visitors.ts";
import { controlRoomSettings, studioSocketSetting } from "#server-settings.ts";
import { socketStudioControl } from "#studio/socket-studio-control.ts";
import type { BoxAddresses } from "#telemetry/box-addresses.ts";

/** The control room as the environment sets it; nothing when it names no studio. */
export const controlRoom = (
	address: PrivateAddress,
	port: number,
	boxes: BoxAddresses,
	readServer: () => ServerNews,
) =>
	Layer.unwrap(
		Effect.gen(function* () {
			const socket = yield* studioSocketSetting;
			if (Option.isNone(socket)) {
				return Layer.empty;
			}
			const { owners, webDirectory } = yield* controlRoomSettings;
			const box = owners.find((owner) => boxes.has(owner));
			if (box !== undefined) {
				return yield* Effect.die(
					new Error(`${box} is a box: it cannot hold the live`),
				);
			}
			const host = hostOf(address, port);
			yield* Effect.logInfo(
				`control room: http://${host}, for ${owners.join(", ") || "nobody"}`,
			);
			return controlRoomRoutes(
				{ owners: new Set(owners), host },
				webDirectory,
				readServer,
			).pipe(Layer.provide(socketStudioControl(socket.value)));
		}),
	);
