import { describe, expect, it } from "bun:test";
import { Schema } from "effect";
import {
	MeasuredPoint,
	TelemetryPoint,
} from "#telemetry/value-objects/telemetry-point.ts";

const isPoint = Schema.is(TelemetryPoint);
const isMeasured = Schema.is(MeasuredPoint);

const position = (data: Record<string, number | string | null>) => ({
	atMs: 1_800_000_000_000,
	kind: "position",
	data,
});

describe("TelemetryPoint", () => {
	it("takes a kind it does not know as it is", () => {
		const point = { atMs: 1, kind: "tyre-pressure", data: { bar: [2.1, 2.3] } };
		expect(isMeasured(point)).toBe(true);
		expect(Schema.decodeUnknownSync(TelemetryPoint)(point)).toEqual(point);
	});

	it.each([
		{ latitude: 47.9, longitude: -1.6, altitude: null },
		{ latitude: -90, longitude: 180, altitude: -12.5 },
	])("takes the position %p", (data) => {
		expect(isMeasured(position(data))).toBe(true);
	});

	it.each([
		{ latitude: 90.1, longitude: 0, altitude: null },
		{ latitude: 0, longitude: -181, altitude: null },
		{ latitude: "47.9", longitude: 0, altitude: null },
		{ latitude: 0, altitude: null },
	])("refuses the position %p on the box", (data) => {
		expect(isMeasured(position(data))).toBe(false);
	});

	it.each([
		{ atMs: -1, kind: "power", data: {} },
		{ atMs: 1.5, kind: "power", data: {} },
		{ atMs: 1, kind: "Power!", data: {} },
		{ atMs: 1, kind: "power", data: 3 },
		{ atMs: 1, kind: "power", data: { note: "é".repeat(2048) } },
	])("refuses what is not a point", (point) => {
		expect(isPoint(point)).toBe(false);
	});
});
