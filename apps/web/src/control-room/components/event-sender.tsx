import type { EventKind } from "@freewheel/domain/studio/value-objects/cue";
import type { Id } from "@freewheel/domain/studio/value-objects/id";
import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { HeldValue } from "@freewheel/domain/studio/value-objects/value";
import { useState } from "react";
import type { RoomControls } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

type Said = Readonly<Record<Id, HeldValue>>;

/** One thing that happens: a button when there is nothing more to say, a small form otherwise. */
const EventForm = ({
	show,
	event,
	controls,
}: {
	readonly show: Show;
	readonly event: EventKind;
	readonly controls: RoomControls;
}) => {
	const { room: words } = useMessages();
	const [said, setSaid] = useState<Said>({});
	const tell = (all: Said) => {
		controls.ask({ do: "event", event: event.id, said: all });
		setSaid({});
	};
	const { details } = event;
	if (details.length === 0) {
		return (
			<button type="button" className="wide" onClick={() => tell({})}>
				{event.name}
			</button>
		);
	}
	const say = (value: Id, what: HeldValue) => {
		const all = { ...said, [value]: what };
		// The last thing to pick is the last tap.
		const isWhole = details.every((detail) => detail.value in all);
		if (isWhole && details.every(({ list }) => list !== null)) {
			tell(all);
		} else {
			setSaid(all);
		}
	};
	const isWhole = details.every(({ value }) => (said[value] ?? "") !== "");
	const needsSending = details.some(({ list }) => list === null);
	return (
		<form
			className="event"
			onSubmit={(submit) => {
				submit.preventDefault();
				tell(said);
			}}
		>
			<h3>{event.name}</h3>
			{details.map(({ value, list }) => {
				const slot = show.values.find(({ id }) => id === value);
				const entries = show.lists.find(({ id }) => id === list)?.entries;
				if (entries !== undefined) {
					return (
						<div key={value} className="entries">
							{entries.map((entry) => (
								<button
									key={entry.id}
									type="button"
									aria-pressed={said[value] === entry.id}
									onClick={() => say(value, entry.id)}
								>
									{entry.name}
								</button>
							))}
						</div>
					);
				}
				const isNumber = slot?.kind === "number";
				return (
					<input
						key={value}
						type={isNumber ? "number" : "text"}
						step="any"
						aria-label={slot?.name ?? value}
						placeholder={slot?.name}
						value={said[value] ?? ""}
						onChange={({ target }) =>
							say(
								value,
								isNumber && target.value !== ""
									? target.valueAsNumber
									: target.value,
							)
						}
					/>
				);
			})}
			{needsSending && (
				<button type="submit" className="strong" disabled={!isWhole}>
					{words.send}
				</button>
			)}
		</form>
	);
};

/** What people tell the studio when it happens; its cues do the rest. */
export const EventSender = ({
	show,
	controls,
}: {
	readonly show: Show;
	readonly controls: RoomControls;
}) => {
	const { room: words } = useMessages();
	return (
		show.events.length > 0 && (
			<section>
				<h2>{words.events}</h2>
				{show.events.map((event) => (
					<EventForm
						key={event.id}
						show={show}
						event={event}
						controls={controls}
					/>
				))}
			</section>
		)
	);
};
