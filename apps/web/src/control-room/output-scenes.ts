import type { Id } from "@freewheel/domain/studio/value-objects/id";
import type { Output, Show } from "@freewheel/domain/studio/value-objects/show";
import type { OutputNews } from "@freewheel/domain/studio/value-objects/studio-news";

export interface SceneChoice {
	readonly id: Id;
	readonly name: string;
	/** `next`: people chose it, and it comes back once what is on air ends. */
	readonly place: "shown" | "next" | "other";
}

/**
 * The scenes to choose from for an output: those drawn for its size, without the private ones, which have their own
 * button.
 */
export const scenesOf = (
	show: Show,
	output: Output,
	news: OutputNews,
): ReadonlyArray<SceneChoice> => {
	const hidden = new Set<string>(
		show.outputs.flatMap(({ scenes }) =>
			scenes.kind === "own" ? [scenes.private] : [],
		),
	);
	return show.scenes
		.filter(
			({ id, width, height }) =>
				width === output.width && height === output.height && !hidden.has(id),
		)
		.map(({ id, name }) => ({
			id,
			name,
			place:
				id === news.shown ? "shown" : id === news.chosen ? "next" : "other",
		}));
};
