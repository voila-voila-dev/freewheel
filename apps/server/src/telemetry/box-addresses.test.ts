import { describe, expect, it } from "bun:test";
import { parseBoxAddresses } from "#telemetry/box-addresses.ts";

const KEY = "3f".repeat(32);

describe("parseBoxAddresses", () => {
	it("reads an address and a key per line", () => {
		const boxes = parseBoxAddresses(
			`# the boxes\n\n10.9.0.2 ${KEY} # the bike\n  10.9.0.3\tplaintext\n`,
		);
		expect([...boxes].map(([address, box]) => `${address} ${box}`)).toEqual([
			`10.9.0.2 ${KEY}`,
			"10.9.0.3 plaintext",
		]);
	});

	it.each([
		`51.15.0.1 ${KEY}`,
		"10.9.0.2 ../../etc/passwd",
		"10.9.0.2",
		`10.9.0.2 ${KEY} more`,
		`10.9.0.2 ${KEY}\n10.9.0.2 plaintext`,
	])("refuses %p, saying which line", (text) => {
		expect(() => parseBoxAddresses(text)).toThrow(/line \d/);
	});
});
