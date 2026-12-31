import { ago, size } from "@freewheel/at-a-glance/amounts";
import { fill } from "@freewheel/at-a-glance/messages";
import { recordingsSentence } from "@freewheel/at-a-glance/recordings-sentence";
import type { ServerNews } from "@freewheel/domain/telemetry/value-objects/server-news";
import { useMessages } from "#/i18n/messages.ts";

const BOX_NAME_LETTERS = 9;

/** What each box has recorded, and whether it is safe on the server. Never where the box is. */
export const Recordings = ({ server }: { readonly server: ServerNews }) => {
	const { room: words, glance } = useMessages();
	const { nowMs, boxes, freeBytes } = server;
	return (
		<section>
			<h2>{words.recordings}</h2>
			{boxes.length === 0 && <p className="quiet">{words.noBox}</p>}
			{boxes.map(({ box, lastNewsMs, lastPositionMs, upload }) => (
				<div key={box}>
					{boxes.length > 1 && (
						<h3>{fill(words.box, { box: box.slice(0, BOX_NAME_LETTERS) })}</h3>
					)}
					<p>{recordingsSentence(upload, glance)}</p>
					{upload !== null && upload.total_bytes > 0 && (
						<progress value={upload.safe_bytes} max={upload.total_bytes} />
					)}
					<dl>
						<dt>{words.lastNews}</dt>
						<dd>{ago(lastNewsMs, nowMs, glance)}</dd>
						<dt>{words.lastPosition}</dt>
						<dd>
							{lastPositionMs === null
								? words.none
								: ago(lastPositionMs, nowMs, glance)}
						</dd>
					</dl>
				</div>
			))}
			<dl>
				<dt>{words.serverDisk}</dt>
				<dd>{fill(words.free, { size: size(freeBytes, glance) })}</dd>
			</dl>
		</section>
	);
};
