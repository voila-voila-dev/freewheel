import type { StudioCommand } from "@freewheel/domain/studio/value-objects/studio-command";
import { useCallback, useEffect, useState } from "react";
import { emptyRoom, follow, type Room } from "#/control-room/room.ts";
import type { CommandResult, RoomLink } from "#/control-room/room-link.ts";

const PROBLEM_SHOWN_FOR_MS = 8000;

/** What was asked and is not done. */
export type CommandProblem = Exclude<CommandResult, { kind: "done" }>;

export interface RoomControls {
	readonly ask: (command: StudioCommand) => void;
	/** Whether this very command waits for its answer. */
	readonly isAsked: (command: StudioCommand) => boolean;
	readonly problem: CommandProblem | null;
}

/** The room as the server tells it, for as long as the page is there. */
export const useRoom = (link: RoomLink): Room => {
	const [room, setRoom] = useState(emptyRoom);
	useEffect(
		() =>
			link.listen({
				update: (update) => setRoom((before) => follow(before, update)),
				lost: () => setRoom((before) => ({ ...before, link: "lost" })),
			}),
		[link],
	);
	return room;
};

/** What people do in the room. */
export const useRoomControls = (link: RoomLink): RoomControls => {
	const [asked, setAsked] = useState<ReadonlyArray<string>>([]);
	const [problem, setProblem] = useState<CommandProblem | null>(null);
	useEffect(() => {
		if (problem !== null) {
			const timer = setTimeout(() => setProblem(null), PROBLEM_SHOWN_FOR_MS);
			return () => clearTimeout(timer);
		}
	}, [problem]);
	const ask = useCallback(
		async (command: StudioCommand) => {
			const text = JSON.stringify(command);
			setAsked((all) => [...all, text]);
			setProblem(null);
			const result = await link.ask(command);
			setAsked((all) => all.toSpliced(all.indexOf(text), 1));
			if (result.kind !== "done") {
				setProblem(result);
			}
		},
		[link],
	);
	return {
		ask,
		isAsked: (command) => asked.includes(JSON.stringify(command)),
		problem,
	};
};
