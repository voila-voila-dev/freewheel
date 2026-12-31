import { Database } from "bun:sqlite";

/** How long a reader waits for a writer, and the other way round. */
const BUSY_TIMEOUT_MS = 5000;
/** The one version of the tables so far. A program never touches tables made by a newer one. */
const TABLES_VERSION = 1;

/**
 * Opens the database at `path`, made with `tables` if it is new.
 *
 * `synchronous = FULL`: a commit is on the disk before it returns. With less, a power cut could take back points
 * already numbered and sent, and their numbers would be given again to others.
 */
export const openDatabase = (path: string, tables: string): Database => {
	const database = new Database(path, { create: true, strict: true });
	try {
		database.run(`PRAGMA busy_timeout = ${BUSY_TIMEOUT_MS}`);
		database.run("PRAGMA journal_mode = WAL");
		database.run("PRAGMA synchronous = FULL");
		database
			.transaction(() => {
				const version = database
					.query<{ user_version: number }, []>("PRAGMA user_version")
					.get()?.user_version;
				if (version === 0) {
					database.run(tables);
					database.run(`PRAGMA user_version = ${TABLES_VERSION}`);
				} else if (version !== TABLES_VERSION) {
					throw new Error(`${path} was made by a newer version (${version})`);
				}
			})
			.immediate();
		return database;
	} catch (error) {
		database.close();
		throw error;
	}
};
