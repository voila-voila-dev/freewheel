import { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import { Config } from "effect";

/** The database, in the server's directory. */
export const DATABASE_FILE = "telemetry.sqlite";

/** Where the server keeps what it must not lose. */
export const directorySetting = Config.NonEmptyString("FREEWHEEL_SERVER_DIR");

/** What the environment says. */
export const serverSettings = Config.all({
	/** Its address in the tunnel: nothing here is for the internet. */
	address: Config.schema(PrivateAddress, "FREEWHEEL_SERVER_ADDRESS"),
	port: Config.Port("FREEWHEEL_SERVER_PORT").pipe(Config.withDefault(7000)),
	directory: directorySetting,
	/** Which box is behind each address (`parseBoxAddresses`), read once, at start. */
	boxes: Config.NonEmptyString("FREEWHEEL_BOXES"),
	/** Where `freewheel-archiver` reads the recordings' real names, under the same name. */
	namesDirectory: Config.NonEmptyString("FREEWHEEL_ARCHIVE_NAMES_DIR"),
});

/** The socket `freewheel-studio` is held by (its `control`). Without it, there is no control room. */
export const studioSocketSetting = Config.option(
	Config.NonEmptyString("FREEWHEEL_STUDIO_SOCKET"),
);

/** What the control room needs. */
export const controlRoomSettings = Config.all({
	/** The owner's devices, by their addresses in the tunnel, a comma between two. */
	owners: Config.Array(PrivateAddress, "FREEWHEEL_OWNER_ADDRESSES"),
	/** Where `apps/web` is, built. */
	webDirectory: Config.NonEmptyString("FREEWHEEL_WEB_DIR"),
});
