import type { Database } from "bun:sqlite";
import { NumbersTaken } from "@freewheel/domain/telemetry/errors/numbers-taken";
import type { StoreFailed } from "@freewheel/domain/telemetry/errors/store-failed";
import type { BoxId } from "@freewheel/domain/telemetry/value-objects/box-id";
import {
	type PointsDelivery,
	receiptOf,
} from "@freewheel/domain/telemetry/value-objects/points-delivery";
import { openDatabase } from "@freewheel/sqlite/open-database";
import { tryStore } from "@freewheel/sqlite/try-store";
import { Effect, Layer } from "effect";
import { TelemetryStore } from "#telemetry/telemetry-store.ts";
import { TELEMETRY_TABLES } from "#telemetry/telemetry-tables.ts";

type PointRow = [string, string, number, number, string, string, number];

const make = (database: Database): TelemetryStore["Service"] => {
	const add = database.query<null, PointRow>(
		"INSERT OR IGNORE INTO points VALUES (?, ?, ?, ?, ?, ?, ?)",
	);
	const held = database.query<
		{ at_ms: number; kind: string; data: string },
		[string, string, number]
	>(
		"SELECT at_ms, kind, data FROM points WHERE box = ? AND outbox = ? AND seq = ?",
	);
	const heardFrom = database.query<null, [string, number]>(
		`INSERT INTO boxes (box, last_news_ms) VALUES (?, ?)
		 ON CONFLICT DO UPDATE SET last_news_ms = excluded.last_news_ms`,
	);
	const uploadIs = database.query<null, [string, number, string | null]>(
		`INSERT INTO boxes (box, last_news_ms, upload) VALUES (?, ?, ?)
		 ON CONFLICT DO UPDATE SET last_news_ms = excluded.last_news_ms, upload = excluded.upload`,
	);

	const keep = database.transaction((box: BoxId, delivery: PointsDelivery) => {
		const now = Date.now();
		for (const { seq, item } of delivery.entries) {
			const { atMs, kind } = item;
			const data = JSON.stringify(item.data);
			const added = add.run(box, delivery.outbox, seq, atMs, kind, data, now);
			if (added.changes === 0) {
				const known = held.get(box, delivery.outbox, seq);
				if (
					known?.at_ms !== atMs ||
					known.kind !== kind ||
					known.data !== data
				) {
					throw new NumbersTaken();
				}
			}
		}
		heardFrom.run(box, now);
	});

	return {
		keepPoints: (box, delivery) =>
			Effect.try({
				try: () => {
					keep.immediate(box, delivery);
					return receiptOf(delivery);
				},
				catch: (error) => error,
			}).pipe(
				Effect.catch(
					(error): Effect.Effect<never, StoreFailed | NumbersTaken> =>
						error instanceof NumbersTaken
							? Effect.fail(error)
							: tryStore(() => {
									throw error;
								}),
				),
			),
		keepUpload: (box, upload) =>
			tryStore(() => {
				uploadIs.run(box, Date.now(), upload);
			}),
	};
};

/**
 * [`TelemetryStore`] in the SQLite database at `path`. A damaged one stops the server, on purpose: the boxes keep
 * their points meanwhile, and nothing is lost.
 */
export const sqliteTelemetryStore = (
	path: string,
): Layer.Layer<TelemetryStore> =>
	Layer.effect(
		TelemetryStore,
		Effect.acquireRelease(
			Effect.sync(() => openDatabase(path, TELEMETRY_TABLES)),
			(database) => Effect.sync(() => database.close()),
		).pipe(Effect.map(make)),
	);
