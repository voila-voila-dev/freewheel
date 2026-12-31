import { fill } from "@freewheel/at-a-glance/messages";
import { noticesOf } from "#/control-room/notices.ts";
import type { Room } from "#/control-room/room.ts";
import type { CommandProblem } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

/** What is not as it should be, and what was asked but not done. */
export const Notices = ({
	room,
	problem,
}: {
	readonly room: Room;
	readonly problem: CommandProblem | null;
}) => {
	const messages = useMessages();
	const notices = noticesOf(room, messages);
	return (
		<div className="notices" aria-live="polite">
			{problem !== null && (
				<p className="notice bad" role="alert">
					{problem.kind === "refused"
						? fill(messages.room.refused, { reason: problem.reason })
						: messages.room.notHeard}
				</p>
			)}
			{notices.map(({ tone, text }) => (
				<p key={text} className={`notice ${tone}`}>
					{text}
				</p>
			))}
		</div>
	);
};
