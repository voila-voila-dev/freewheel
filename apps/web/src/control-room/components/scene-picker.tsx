import { fill } from "@freewheel/at-a-glance/messages";
import type { Output, Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { type SceneChoice, scenesOf } from "#/control-room/output-scenes.ts";
import type { RoomControls } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

/** The scenes of an output, one tap each. */
export const ScenePicker = ({
	show,
	news,
	output,
	controls,
}: {
	readonly show: Show;
	readonly news: StudioNews;
	readonly output: Output;
	readonly controls: RoomControls;
}) => {
	const { room: words } = useMessages();
	const itsNews = news.state.outputs.find(({ id }) => id === output.id);
	if (itsNews === undefined) {
		return null;
	}
	const { scenes } = output;
	if (scenes.kind === "sameAs") {
		const other = show.outputs.find(({ id }) => id === scenes.output);
		return (
			<section>
				<h2>{words.scenes}</h2>
				<p className="quiet">
					{fill(words.sameAsAnother, { output: other?.name ?? "" })}
				</p>
			</section>
		);
	}
	const isLive = news.state.onAir === "live";
	const placeWords: Record<SceneChoice["place"], string> = {
		shown: words.sceneShown,
		next: words.sceneNext,
		other: "",
	};
	const { id: outputId, locked } = itsNews;
	const hold = {
		do: "lock",
		output: outputId,
		locked: !locked,
	} as const;
	const hasCues = show.cues.some(({ views }) =>
		views.some((view) => view.output === outputId),
	);
	return (
		<section>
			<h2>{words.scenes}</h2>
			{!isLive && <p className="quiet">{words.scenesNeedLive}</p>}
			<div className="scenes">
				{scenesOf(show, output, itsNews).map(({ id, name, place }) => {
					const command = {
						do: "choose",
						output: outputId,
						scene: id,
					} as const;
					const here = isLive ? place : "other";
					return (
						<button
							key={id}
							type="button"
							className={`scene ${here}`}
							disabled={!isLive}
							aria-pressed={here === "shown"}
							aria-busy={controls.isAsked(command)}
							onClick={() => controls.ask(command)}
						>
							{name}
							{here !== "other" && <small>{placeWords[here]}</small>}
						</button>
					);
				})}
			</div>
			{isLive && hasCues && (
				<button
					type="button"
					className="toggle"
					role="switch"
					aria-checked={locked}
					aria-busy={controls.isAsked(hold)}
					onClick={() => controls.ask(hold)}
				>
					<span>
						{words.hold}
						<small>{words.holdWhy}</small>
					</span>
				</button>
			)}
		</section>
	);
};
