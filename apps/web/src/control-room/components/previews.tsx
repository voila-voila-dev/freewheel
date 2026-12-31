import { fill } from "@freewheel/at-a-glance/messages";
import type { Output, Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { Preview } from "#/control-room/components/preview.tsx";
import type { RoomLink } from "#/control-room/room-link.ts";
import { useMessages } from "#/i18n/messages.ts";

const CAMERA_RATIO = 16 / 9;

/** What viewers see, large, and what each camera sees, small. */
export const Previews = ({
	link,
	show,
	news,
	output,
}: {
	readonly link: RoomLink;
	readonly show: Show;
	readonly news: StudioNews;
	readonly output: Output;
}) => {
	const { room: words } = useMessages();
	const { state } = news;
	const isLive = state.onAir === "live";
	const shown = state.outputs.find(({ id }) => id === output.id)?.shown;
	const scene = show.scenes.find(({ id }) => id === shown)?.name ?? "";
	return (
		<section className="previews">
			<Preview
				link={link}
				of={`outputs/${output.id}`}
				label={isLive ? `${words.onAir} · ${scene}` : words.offAir}
				isWanted={isLive}
				ratio={output.width / output.height}
				className={isLive ? "on-air" : ""}
			/>
			<div className="cameras">
				{state.cameras.map(({ id, through }) => {
					const camera = show.cameras.find((one) => one.id === id)?.name ?? id;
					const isThere = through !== null;
					return (
						<Preview
							key={id}
							link={link}
							of={`cameras/${id}`}
							label={fill(isThere ? words.cameraThere : words.cameraMissing, {
								camera,
							})}
							isWanted={isThere}
							ratio={CAMERA_RATIO}
						/>
					);
				})}
			</div>
		</section>
	);
};
