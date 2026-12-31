import { Database } from "bun:sqlite";
import { statfsSync } from "node:fs";
import type {
	BoxNews,
	ServerNews,
} from "@freewheel/domain/telemetry/value-objects/server-news";
import { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";
import { Schema } from "effect";

const decodeUpload = Schema.decodeUnknownSync(
	Schema.NullOr(Schema.fromJsonString(UploadStatus)),
);

/** What the server knows now, read from its disk: it answers even when the server is stopped. */
export const readServerStatus = (databasePath: string): ServerNews => {
	const database = new Database(databasePath, { readonly: true, strict: true });
	try {
		const boxes = database
			.query<
				{
					box: string;
					last_news_ms: number;
					upload: string | null;
					last_position_ms: number | null;
				},
				[]
			>(
				`SELECT box, last_news_ms, upload,
				   (SELECT max(at_ms) FROM points WHERE points.box = boxes.box AND kind = 'position') AS last_position_ms
				 FROM boxes ORDER BY box`,
			)
			.all()
			.map(
				(row): BoxNews => ({
					box: row.box,
					lastNewsMs: row.last_news_ms,
					lastPositionMs: row.last_position_ms,
					upload: decodeUpload(row.upload),
				}),
			);
		const disk = statfsSync(databasePath);
		return { nowMs: Date.now(), boxes, freeBytes: disk.bavail * disk.bsize };
	} finally {
		database.close();
	}
};
