import { Database, SQLiteError } from "bun:sqlite";
import { existsSync, renameSync } from "node:fs";
import { TelemetryOutbox } from "@freewheel/domain/telemetry/services/telemetry-outbox";
import type { OutboxId } from "@freewheel/domain/telemetry/value-objects/outbox-id";
import {
	MOST_POINTS_PER_DELIVERY,
	PointsDelivery,
} from "@freewheel/domain/telemetry/value-objects/points-delivery";
import type { TelemetryPoint } from "@freewheel/domain/telemetry/value-objects/telemetry-point";
import { openDatabase } from "@freewheel/sqlite/open-database";
import { tryStore } from "@freewheel/sqlite/try-store";
import { Effect, Layer, Schema } from "effect";

/** Batches remembered, so that one given again is known: far more than a program can have waiting. */
const BATCHES_REMEMBERED = 1000;
/** SQLite's files beside the database. */
const FILE_SUFFIXES = ["", "-wal", "-shm"];
const DAMAGED = ["SQLITE_CORRUPT", "SQLITE_NOTADB"];

/** `AUTOINCREMENT`: a number is never given again, even once every point has left. */
const TABLES = `
	CREATE TABLE name (outbox TEXT NOT NULL);
	INSERT INTO name VALUES (lower(hex(randomblob(16))));
	CREATE TABLE points (seq INTEGER PRIMARY KEY AUTOINCREMENT, item TEXT NOT NULL);
	CREATE TABLE batches (number INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE);
`;

const decodeDelivery = Schema.decodeUnknownSync(PointsDelivery);

const checked = (path: string): Database => {
	const database = openDatabase(path, TABLES);
	const verdict = database
		.query<{ quick_check: string }, []>("PRAGMA quick_check(1)")
		.get()?.quick_check;
	if (verdict !== "ok") {
		database.close();
		throw new SQLiteError(`SQLITE_CORRUPT: ${verdict}`);
	}
	return database;
};

const isDamage = (error: unknown): boolean =>
	error instanceof Error &&
	DAMAGED.some(
		(code) =>
			("code" in error && String(error.code).startsWith(code)) ||
			error.message.startsWith(code),
	);

/** A damaged database is set aside, never deleted: a ride goes on without its past points, not without telemetry. */
const openOrSetAside = Effect.fnUntraced(function* (path: string) {
	try {
		return checked(path);
	} catch (error) {
		if (!isDamage(error)) {
			throw error;
		}
	}
	const aside = `${path}.damaged-${Date.now()}`;
	for (const suffix of FILE_SUFFIXES) {
		if (existsSync(path + suffix)) {
			renameSync(path + suffix, aside + suffix);
		}
	}
	yield* Effect.logError(
		`the outbox was damaged: set aside as ${aside}, a new one starts`,
	);
	return checked(path);
});

const make = (database: Database): TelemetryOutbox["Service"] => {
	const name = database.query<{ outbox: OutboxId }, []>(
		"SELECT outbox FROM name",
	);
	const oldest = database.query<{ seq: number; item: string }, [number]>(
		"SELECT seq, item FROM points ORDER BY seq LIMIT ?",
	);
	const remember = database.query<null, [string]>(
		"INSERT OR IGNORE INTO batches (id) VALUES (?)",
	);
	const forget = database.query<null, [number]>(
		"DELETE FROM batches WHERE number <= (SELECT max(number) FROM batches) - ?",
	);
	const add = database.query<null, [string]>(
		"INSERT INTO points (item) VALUES (?)",
	);
	const remove = database.query<null, [number, string]>(
		"DELETE FROM points WHERE seq <= ? AND (SELECT outbox FROM name) = ?",
	);

	const keep = database.transaction(
		(batch: string, points: ReadonlyArray<TelemetryPoint>) => {
			if (remember.run(batch).changes === 0) {
				return;
			}
			forget.run(BATCHES_REMEMBERED);
			for (const point of points) {
				add.run(JSON.stringify(point));
			}
		},
	);

	return {
		keep: (batch, points) => tryStore(() => keep.immediate(batch, points)),
		nextDelivery: tryStore(() => {
			const entries = oldest.all(MOST_POINTS_PER_DELIVERY);
			return entries.length === 0
				? null
				: decodeDelivery({
						outbox: name.get()?.outbox,
						entries: entries.map(({ seq, item }) => ({
							seq,
							item: JSON.parse(item),
						})),
					});
		}),
		acknowledge: (receipt) =>
			tryStore(() => {
				remove.run(receipt.acknowledgedSeq, receipt.outbox);
			}),
		rename: tryStore(() => {
			database.run("UPDATE name SET outbox = lower(hex(randomblob(16)))");
		}),
	};
};

/** [`TelemetryOutbox`] in the SQLite database at `path`. */
export const sqliteOutbox = (path: string): Layer.Layer<TelemetryOutbox> =>
	Layer.effect(
		TelemetryOutbox,
		Effect.acquireRelease(openOrSetAside(path), (database) =>
			Effect.sync(() => database.close()),
		).pipe(Effect.map(make)),
	);
