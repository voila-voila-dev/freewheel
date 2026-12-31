import type { Show } from "@freewheel/domain/studio/value-objects/show";
import type { StudioNews } from "@freewheel/domain/studio/value-objects/studio-news";
import type {
	HeldValue,
	ValueSlot,
} from "@freewheel/domain/studio/value-objects/value";
import { useState } from "react";
import type { RoomControls } from "#/control-room/use-room.ts";
import { useMessages } from "#/i18n/messages.ts";

interface EditorProps {
	readonly slot: ValueSlot;
	readonly held: HeldValue;
	readonly controls: RoomControls;
}

const TextEditor = ({ slot, held, controls }: EditorProps) => {
	const { room: words } = useMessages();
	const [text, setText] = useState("");
	const clear = { do: "set", value: slot.id, to: "" } as const;
	const isShown = held !== null && held !== "";
	return (
		<form
			className="value"
			onSubmit={(submit) => {
				submit.preventDefault();
				controls.ask({ do: "set", value: slot.id, to: text });
				setText("");
			}}
		>
			<h3>{slot.name}</h3>
			<p className={isShown ? "held" : "quiet"}>
				{isShown ? held : words.nothingShown}
			</p>
			<input
				type="text"
				aria-label={slot.name}
				value={text}
				enterKeyHint="send"
				onChange={({ target }) => setText(target.value)}
			/>
			<div className="row">
				<button
					type="button"
					disabled={!isShown}
					aria-busy={controls.isAsked(clear)}
					onClick={() => controls.ask(clear)}
				>
					{words.clear}
				</button>
				<button type="submit" className="strong" disabled={text === ""}>
					{words.show}
				</button>
			</div>
		</form>
	);
};

const NumberEditor = ({ slot, held, controls }: EditorProps) => {
	const { room: words } = useMessages();
	const number = typeof held === "number" ? held : 0;
	const step = (by: number, sign: string, label: string) => (
		<button
			type="button"
			aria-label={`${slot.name}: ${label}`}
			onClick={() =>
				controls.ask({ do: "set", value: slot.id, to: number + by })
			}
		>
			{sign}
		</button>
	);
	return (
		<div className="value number">
			<h3>{slot.name}</h3>
			{step(-1, "−", words.less)}
			<output>{number}</output>
			{step(1, "+", words.more)}
		</div>
	);
};

/** What people change on screen: the show says which values. */
export const ValueEditor = ({
	show,
	news,
	controls,
}: {
	readonly show: Show;
	readonly news: StudioNews;
	readonly controls: RoomControls;
}) => {
	const { room: words } = useMessages();
	const slots = show.values.filter(
		({ byHand, kind }) => byHand && kind !== "file",
	);
	return (
		slots.length > 0 && (
			<section>
				<h2>{words.texts}</h2>
				{slots.map((slot) => {
					const Editor = slot.kind === "number" ? NumberEditor : TextEditor;
					return (
						<Editor
							key={slot.id}
							slot={slot}
							held={news.state.values[slot.id] ?? null}
							controls={controls}
						/>
					);
				})}
			</section>
		)
	);
};
