import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { Deferred, Effect } from "effect";
import { listenToStudio } from "#studio/studio-connection.ts";
import type { StudioView } from "#studio/studio-control.ts";

const ANSWER_WITHIN = "3 seconds";

/** The studio as it is now, asked once; no news when it does not answer. */
export const askStudioView = (path: string): Effect.Effect<StudioView> =>
	Effect.gen(function* () {
		const heard = yield* Deferred.make<StudioView>();
		let show: Show | null = null;
		const listening = listenToStudio(path, {
			connected: () => {},
			show: (itsShow) => {
				show = itsShow;
			},
			news: (news: StudioNews) =>
				Deferred.doneUnsafe(heard, Effect.succeed({ show, news })),
			answer: () => {},
			preview: () => {},
		});
		const nothing = { show: null, news: null };
		return yield* Effect.raceFirst(
			Deferred.await(heard),
			listening.pipe(Effect.as<StudioView>(nothing)),
		).pipe(
			Effect.timeoutOrElse({
				duration: ANSWER_WITHIN,
				orElse: () => Effect.succeed(nothing),
			}),
		);
	});
