import { StudioRefused } from "@freewheel/domain/studio/errors/studio-refused";
import { StudioUnavailable } from "@freewheel/domain/studio/errors/studio-unavailable";
import { Effect, Layer, Option, PubSub, Stream } from "effect";
import { requestFrame } from "#studio/frames.ts";
import { listenToStudio } from "#studio/studio-connection.ts";
import {
	type Preview,
	StudioControl,
	type StudioView,
} from "#studio/studio-control.ts";

const CALL_AGAIN_AFTER = "500 millis";
const ANSWER_WITHIN = "3 seconds";
/** The studio makes previews for 3 s each time it is asked to. */
const WATCH_EVERY_MS = 1000;
/** An older preview is not what the camera shows any more. */
const FRESH_FOR_MS = 1000;
const PREVIEW_WITHIN = "2 seconds";
/** Previews that wait for a reader: a round of them. */
const MOST_PREVIEWS = 16;

type Send = (frame: Uint8Array) => boolean;

/** [`StudioControl`] by the socket at `path`, called again for as long as the server lives. */
export const socketStudioControl = (path: string): Layer.Layer<StudioControl> =>
	Layer.effect(
		StudioControl,
		Effect.gen(function* () {
			// Only the last view matters: whoever is slow gets that one.
			const views = yield* PubSub.sliding<StudioView>({
				capacity: 1,
				replay: 1,
			});
			const newPreviews = yield* PubSub.sliding<string>(MOST_PREVIEWS);
			const previews = new Map<string, Preview & { readonly atMs: number }>();
			const waiting = new Map<number, (refused: string | null) => void>();
			let view: StudioView = { show: null, news: null };
			let send: Send = () => false;
			let requests = 0;
			let watchedMs = 0;
			// Greater than those of the server that ran before this one: pages remember them.
			let lastPreview = Date.now();

			const see = (change: Partial<StudioView>) => {
				view = { ...view, ...change };
				PubSub.publishUnsafe(views, view);
			};
			see({});

			const listening = listenToStudio(path, {
				connected: (sendNow) => {
					send = sendNow;
				},
				show: (show) => see({ show }),
				news: (news) => see({ news }),
				answer: (number, refused) => waiting.get(number)?.(refused),
				preview: (name, jpeg) => {
					lastPreview += 1;
					previews.set(name, { number: lastPreview, jpeg, atMs: Date.now() });
					PubSub.publishUnsafe(newPreviews, name);
				},
			});
			let lastReason = "";
			yield* listening.pipe(
				Effect.tap((reason) => {
					send = () => false;
					// Heard since: a new absence, said again.
					const isNew = view.news !== null || reason !== lastReason;
					lastReason = reason;
					see({ news: null });
					return isNew
						? Effect.logWarning(`the studio does not answer: ${reason}`)
						: Effect.void;
				}),
				Effect.andThen(Effect.sleep(CALL_AGAIN_AFTER)),
				Effect.forever,
				Effect.forkScoped,
			);

			const fresh = (name: string, after: number): Option.Option<Preview> => {
				const preview = previews.get(name);
				return preview !== undefined &&
					preview.number > after &&
					Date.now() - preview.atMs < FRESH_FOR_MS
					? Option.some(preview)
					: Option.none();
			};
			const watch = Effect.sync(() => {
				if (Date.now() - watchedMs >= WATCH_EVERY_MS) {
					watchedMs = Date.now();
					send(requestFrame({ watch: true }));
				}
			});

			return {
				views: Stream.fromPubSub(views),
				ask: (command) =>
					Effect.callback<void, StudioRefused | StudioUnavailable>((resume) => {
						requests += 1;
						const number = requests;
						const forget = Effect.sync(() => waiting.delete(number));
						waiting.set(number, (refused) => {
							waiting.delete(number);
							resume(
								refused === null
									? Effect.void
									: Effect.fail(new StudioRefused({ reason: refused })),
							);
						});
						if (!send(requestFrame({ number, ask: command }))) {
							waiting.delete(number);
							resume(Effect.fail(new StudioUnavailable()));
						}
						return forget;
					}).pipe(
						Effect.timeoutOrElse({
							duration: ANSWER_WITHIN,
							orElse: () => Effect.fail(new StudioUnavailable()),
						}),
					),
				preview: (name, after) =>
					Effect.scoped(
						Effect.gen(function* () {
							// Before looking, or one could come in between.
							const coming = yield* PubSub.subscribe(newPreviews);
							yield* watch;
							const known = fresh(name, after);
							if (Option.isSome(known)) {
								return known;
							}
							return yield* Stream.fromSubscription(coming).pipe(
								Stream.filter((one) => one === name),
								Stream.map(() => fresh(name, after)),
								Stream.filter(Option.isSome),
								Stream.runHead,
								Effect.map(Option.flatten),
								Effect.timeoutOrElse({
									duration: PREVIEW_WITHIN,
									orElse: () => Effect.succeedNone,
								}),
							);
						}),
					),
			};
		}),
	);
