import type { RoomUpdate } from "@freewheel/domain/studio/value-objects/room-update";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";

/** All that the control room knows. It never guesses: what it shows is what the studio said last. */
export interface Room {
	/** `lost`: what is known is old. */
	readonly link: "connecting" | "open" | "lost";
	readonly show: Show | null;
	/** `null` while the studio does not answer. */
	readonly studio: StudioNews | null;
	readonly server: ServerNews | null;
}

export const emptyRoom: Room = {
	link: "connecting",
	show: null,
	studio: null,
	server: null,
};

/** The room once told `update`. */
export const follow = (room: Room, update: RoomUpdate): Room => ({
	...room,
	...update,
	link: "open",
});
