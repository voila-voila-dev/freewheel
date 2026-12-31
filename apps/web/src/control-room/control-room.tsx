import type { Id } from "@freewheel/domain/studio/value-objects/id";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import { useState } from "react";
import { EventSender } from "#/control-room/components/event-sender.tsx";
import { GlanceBar } from "#/control-room/components/glance-bar.tsx";
import { LiveSwitch } from "#/control-room/components/live-switch.tsx";
import { Notices } from "#/control-room/components/notices.tsx";
import { Previews } from "#/control-room/components/previews.tsx";
import { Recordings } from "#/control-room/components/recordings.tsx";
import { SafetyBar } from "#/control-room/components/safety-bar.tsx";
import { ScenePicker } from "#/control-room/components/scene-picker.tsx";
import { ValueEditor } from "#/control-room/components/value-editor.tsx";
import type { Room } from "#/control-room/room.ts";
import type { RoomLink } from "#/control-room/room-link.ts";
import {
	type RoomControls,
	useRoom,
	useRoomControls,
} from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

const OutputTabs = ({
	show,
	chosen,
	onChoose,
}: {
	readonly show: Show;
	readonly chosen: Id;
	readonly onChoose: (output: Id) => void;
}) => {
	const { room: words } = useMessages();
	return (
		show.outputs.length > 1 && (
			<fieldset className="tabs" aria-label={words.outputs}>
				{show.outputs.map(({ id, name }) => (
					<button
						key={id}
						type="button"
						aria-pressed={id === chosen}
						onClick={() => onChoose(id)}
					>
						{name}
					</button>
				))}
			</fieldset>
		)
	);
};

/** The control room, drawn from what is known. */
export const ControlRoomView = ({
	room,
	controls,
	link,
}: {
	readonly room: Room;
	readonly controls: RoomControls;
	readonly link: RoomLink;
}) => {
	const { room: words } = useMessages();
	const [outputId, setOutputId] = useState<Id | null>(null);
	const { show, studio, server } = room;
	const output =
		show?.outputs.find(({ id }) => id === outputId) ?? show?.outputs[0];
	return (
		<div className="room">
			<GlanceBar room={room} />
			<main className={room.link === "lost" ? "is-old" : ""}>
				<Notices room={room} problem={controls.problem} />
				{room.link !== "connecting" && show === null && (
					<p className="quiet">{words.noShow}</p>
				)}
				{show !== null && output !== undefined && studio !== null && (
					<>
						<OutputTabs show={show} chosen={output.id} onChoose={setOutputId} />
						<Previews link={link} show={show} news={studio} output={output} />
						<ScenePicker
							show={show}
							news={studio}
							output={output}
							controls={controls}
						/>
						{studio.state.onAir === "live" && (
							<EventSender show={show} controls={controls} />
						)}
						<ValueEditor show={show} news={studio} controls={controls} />
						<LiveSwitch news={studio} controls={controls} />
					</>
				)}
				{server !== null && <Recordings server={server} />}
			</main>
			<SafetyBar news={studio} controls={controls} />
		</div>
	);
};

/** The control room, linked to its server. */
export const ControlRoom = ({ link }: { readonly link: RoomLink }) => (
	<ControlRoomView
		room={useRoom(link)}
		controls={useRoomControls(link)}
		link={link}
	/>
);
