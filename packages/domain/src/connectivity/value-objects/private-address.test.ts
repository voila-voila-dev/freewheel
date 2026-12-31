import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import { PrivateAddress } from "#connectivity/value-objects/private-address.ts";

const isPrivate = Schema.is(PrivateAddress);

describe("PrivateAddress", () => {
	it.each([
		"127.0.0.1",
		"10.9.0.2",
		"172.16.0.1",
		"172.31.255.1",
		"192.168.1.4",
		"100.64.0.1",
		"::1",
		"fd12:3456::1",
	])("takes %s", (address) => {
		expect(isPrivate(address)).toBe(true);
	});

	it.each([
		"0.0.0.0",
		"::",
		"51.15.0.1",
		"172.32.0.1",
		"100.128.0.1",
		"2001:db8::1",
		"fe80::1",
		"10.example.com",
		"localhost",
		"",
	])("refuses %p", (address) => {
		expect(isPrivate(address)).toBe(false);
	});
});
