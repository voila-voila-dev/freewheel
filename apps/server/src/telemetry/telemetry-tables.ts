/**
 * `points`: a point is known by its box, its outbox and its number. `data` is the point's own JSON.
 * `boxes`: the last news of each. Times are Unix milliseconds: `at_ms` by the box's clock, `received_at_ms` by the
 * server's.
 */
export const TELEMETRY_TABLES = `
	CREATE TABLE points (
		box TEXT NOT NULL,
		outbox TEXT NOT NULL,
		seq INTEGER NOT NULL,
		at_ms INTEGER NOT NULL,
		kind TEXT NOT NULL,
		data TEXT NOT NULL,
		received_at_ms INTEGER NOT NULL,
		PRIMARY KEY (box, outbox, seq)
	) WITHOUT ROWID;
	CREATE INDEX points_by_time ON points (box, kind, at_ms);
	CREATE TABLE boxes (
		box TEXT PRIMARY KEY,
		last_news_ms INTEGER NOT NULL,
		upload TEXT
	) WITHOUT ROWID;
`;
