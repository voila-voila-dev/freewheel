import { afterEach, beforeEach, describe, expect, it } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { openDatabase } from "#open-database.ts";

const TABLES = "CREATE TABLE things (name TEXT)";
const FULL = 2;

let directory: string;
let path: string;
beforeEach(() => {
	directory = mkdtempSync(join(tmpdir(), "freewheel-sqlite-"));
	path = join(directory, "test.sqlite");
});
afterEach(() => rmSync(directory, { recursive: true }));

describe("openDatabase", () => {
	it("writes each commit to the disk, in a log beside the database", () => {
		const database = openDatabase(path, TABLES);
		expect(database.query("PRAGMA synchronous").get()).toEqual({
			synchronous: FULL,
		});
		expect(database.query("PRAGMA journal_mode").get()).toEqual({
			journal_mode: "wal",
		});
		database.close();
	});

	it("keeps what is there when opened again", () => {
		const first = openDatabase(path, TABLES);
		first.run("INSERT INTO things VALUES ('bike')");
		first.close();
		const second = openDatabase(path, TABLES);
		expect(second.query("SELECT name FROM things").all()).toEqual([
			{ name: "bike" },
		]);
		second.close();
	});

	it("does not touch the tables of a newer version", () => {
		const database = openDatabase(path, TABLES);
		database.run("PRAGMA user_version = 2");
		database.close();
		expect(() => openDatabase(path, TABLES)).toThrow("newer version");
	});
});
