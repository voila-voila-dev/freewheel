import { Schema } from "effect";

/** Loopback, the private networks, the carriers' shared one, IPv6 unique local addresses. */
const PRIVATE_ADDRESSES: ReadonlyArray<RegExp> = [
	/^127\.\d+\.\d+\.\d+$/,
	/^10\.\d+\.\d+\.\d+$/,
	/^192\.168\.\d+\.\d+$/,
	/^172\.(1[6-9]|2\d|3[01])\.\d+\.\d+$/,
	/^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d+\.\d+$/,
	/^::1$/,
	/^f[cd][0-9a-f]{2}:[0-9a-f:]+$/,
];

/**
 * An address no machine of the internet can reach or answer for: where the tunnel's addresses are. The telemetry
 * says where the rider is and goes in clear inside the tunnel: it must never be sent to, or served on, another one.
 */
export const PrivateAddress = Schema.String.check(
	Schema.makeFilter(
		(text) =>
			PRIVATE_ADDRESSES.some((range) => range.test(text)) ||
			"is not an address of the tunnel (a private one)",
	),
).pipe(Schema.brand("PrivateAddress"));

export type PrivateAddress = typeof PrivateAddress.Type;
