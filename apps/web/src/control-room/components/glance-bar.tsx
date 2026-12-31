import { rate } from "@freewheel/at-a-glance/amounts";
import {
	onAirWords,
	platformWords,
	receivedBps,
} from "@freewheel/at-a-glance/live-sentence";
import { fill } from "@freewheel/at-a-glance/messages";
import type { Room } from "#/control-room/room.ts";
import { useMessages } from "#/i18n/messages.ts";

/** Always in sight: is it live, do the platforms take it, does the camera give enough. */
export const GlanceBar = ({ room }: { readonly room: Room }) => {
	const { room: words, glance } = useMessages();
	const { link, studio, show } = room;
	if (link === "connecting") {
		return <header className="glance">{words.connecting}</header>;
	}
	const isLive = studio?.state.onAir === "live";
	const isThere =
		studio?.state.cameras.some(({ through }) => through !== null) ?? false;
	return (
		<header className={`glance ${link === "lost" ? "is-old" : ""}`}>
			<strong className={isLive ? "live" : ""}>
				{onAirWords(studio, show, glance)}
			</strong>
			{studio !== null && (
				<ul>
					{isLive &&
						studio.state.platforms.map((platform) => (
							<li
								key={`${platform.output}/${platform.name}`}
								className={platform.state === "accepted" ? "good" : "bad"}
							>
								{platformWords(platform, glance)}
							</li>
						))}
					<li className={isThere ? "" : "bad"}>
						{isThere
							? fill(glance.boxRate, {
									rate: rate(receivedBps(studio), glance),
								})
							: glance.boxAway}
					</li>
				</ul>
			)}
		</header>
	);
};
