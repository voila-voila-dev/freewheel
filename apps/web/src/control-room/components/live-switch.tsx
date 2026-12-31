import { platformWords } from "@freewheel/at-a-glance/live-sentence";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { ConfirmButton } from "#/control-room/components/confirm-button.tsx";
import type { RoomControls } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

const START = { do: "start" } as const;
const STOP = { do: "stop" } as const;

/** Starts and ends the live, two taps each. */
export const LiveSwitch = ({
	news,
	controls,
}: {
	readonly news: StudioNews;
	readonly controls: RoomControls;
}) => {
	const { room: words, glance } = useMessages();
	const isLive = news.state.onAir === "live";
	const command = isLive ? STOP : START;
	return (
		<section>
			<h2>{words.live}</h2>
			{isLive && (
				<ul className="platforms">
					{news.state.platforms.map((platform) => (
						<li key={`${platform.output}/${platform.name}`}>
							{platformWords(platform, glance)}
						</li>
					))}
				</ul>
			)}
			<ConfirmButton
				key={command.do}
				className={isLive ? "wide danger" : "wide strong"}
				label={isLive ? words.stop : words.start}
				confirm={isLive ? words.stopConfirm : words.startConfirm}
				isBusy={controls.isAsked(command)}
				isDisabled={false}
				onConfirm={() => controls.ask(command)}
			/>
		</section>
	);
};
