import type { RoomLink } from "#/control-room/room-link.ts";
import { usePreview } from "#/control-room/use-preview.ts";
import { useMessages } from "#/i18n/messages.ts";

/** What an output shows, or what a camera sees, a few times a second. */
export const Preview = ({
	link,
	of,
	label,
	isWanted,
	ratio,
	className = "",
}: {
	readonly link: RoomLink;
	/** `outputs/<id>` or `cameras/<id>` */
	readonly of: string;
	readonly label: string;
	readonly isWanted: boolean;
	readonly ratio: number;
	readonly className?: string;
}) => {
	const { room: words } = useMessages();
	const address = usePreview(link, of, isWanted);
	return (
		<figure className={`preview ${className}`} style={{ aspectRatio: ratio }}>
			{address === null ? (
				<p>{words.noPicture}</p>
			) : (
				<img src={address} alt={label} data-preview={of} />
			)}
			<figcaption>{label}</figcaption>
		</figure>
	);
};
