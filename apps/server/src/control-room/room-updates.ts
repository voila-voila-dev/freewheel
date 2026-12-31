import type { RoomUpdate } from "@freewheel/domain/studio/value-objects/room-update";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import { Stream } from "effect";
import type { StudioView } from "#studio/studio-control.ts";

const SERVER_EVERY = "5 seconds";

interface Room {
	readonly show: Show | null;
	readonly studio: StudioNews | null;
	readonly server: ServerNews;
}

/** What changed from one to the other. */
const between = (before: Room | null, after: Room): RoomUpdate => ({
	...(before?.show !== after.show && { show: after.show }),
	...(before?.studio !== after.studio && { studio: after.studio }),
	...(before?.server !== after.server && { server: after.server }),
});

/** Everything one page is told, from its arrival on. */
export const roomUpdates = (
	views: Stream.Stream<StudioView>,
	readServer: () => ServerNews,
): Stream.Stream<RoomUpdate> => {
	const server = Stream.tick(SERVER_EVERY).pipe(Stream.map(readServer));
	return Stream.zipLatestWith(
		views,
		server,
		(view, news): Room => ({
			show: view.show,
			studio: view.news,
			server: news,
		}),
	).pipe(
		// A page that takes nothing for a while gets the last one, not all of them.
		Stream.buffer({ capacity: 1, strategy: "sliding" }),
		Stream.mapAccum(
			() => null as Room | null,
			(before, after) => [after, [between(before, after)]] as const,
		),
	);
};
