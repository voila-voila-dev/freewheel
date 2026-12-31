import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import { ConfirmButton } from "#/control-room/components/confirm-button.tsx";
import type { RoomControls } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

const HIDE = { do: "hide", output: null, private: true } as const;
const SHOW_AGAIN = { do: "hide", output: null, private: false } as const;

/**
 * Under the thumb, whatever the page shows: *Private* and the sound, for every output at once. Hiding takes one tap,
 * showing again two.
 */
export const SafetyBar = ({
	news,
	controls,
}: {
	/** `null` while the studio does not answer: *Private* can still be tried. */
	readonly news: StudioNews | null;
	readonly controls: RoomControls;
}) => {
	const { room: words } = useMessages();
	const outputs = news?.state.outputs ?? [];
	const isPrivate = outputs.length > 0 && outputs.every((one) => one.private);
	const isMuted = outputs.length > 0 && outputs.every((one) => one.muted);
	const mute = { do: "mute", output: null, muted: !isMuted } as const;
	return (
		<nav className="safety">
			<button
				type="button"
				className={isMuted ? "is-muted" : ""}
				aria-pressed={isMuted}
				aria-busy={controls.isAsked(mute)}
				disabled={news?.state.onAir !== "live"}
				onClick={() => controls.ask(mute)}
			>
				{isMuted ? words.unmute : words.mute}
			</button>
			{isPrivate ? (
				<ConfirmButton
					className="is-private"
					label={words.leavePrivate}
					confirm={words.leavePrivateConfirm}
					isBusy={controls.isAsked(SHOW_AGAIN)}
					isDisabled={false}
					onConfirm={() => controls.ask(SHOW_AGAIN)}
				/>
			) : (
				<button
					type="button"
					className="private"
					aria-busy={controls.isAsked(HIDE)}
					onClick={() => controls.ask(HIDE)}
				>
					{words.private}
					<small>{words.privateWhy}</small>
				</button>
			)}
		</nav>
	);
};
