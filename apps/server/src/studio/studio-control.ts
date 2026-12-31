import type { StudioRefused } from "@freewheel/domain/studio/errors/studio-refused";
import type { StudioUnavailable } from "@freewheel/domain/studio/errors/studio-unavailable";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioCommand } from "@freewheel/domain/studio/value-objects/studio-command";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { Context, type Effect, type Option, type Stream } from "effect";

/** The studio, as last heard. */
export interface StudioView {
	/** Kept when the studio goes away; `null` until it was heard once. */
	readonly show: Show | null;
	/** `null` while it does not answer. */
	readonly news: StudioNews | null;
}

export interface Preview {
	/** Always greater than those before it. */
	readonly number: number;
	readonly jpeg: Uint8Array<ArrayBuffer>;
}

/** The studio, held from the server. */
export class StudioControl extends Context.Service<
	StudioControl,
	{
		/** The studio as it is, then each time it changes; a slow reader misses some, never the last. */
		readonly views: Stream.Stream<StudioView>;
		/** Succeeds once the studio did it. */
		readonly ask: (
			command: StudioCommand,
		) => Effect.Effect<void, StudioRefused | StudioUnavailable>;
		/** The first preview of `outputs/<id>` or `cameras/<id>` after this number; none when none comes soon. */
		readonly preview: (
			name: string,
			after: number,
		) => Effect.Effect<Option.Option<Preview>>;
	}
>()("@freewheel/server/studio/StudioControl") {}
