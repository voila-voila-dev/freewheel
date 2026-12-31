import type { PrivateAddress } from "@freewheel/domain/connectivity/value-objects/private-address";
import { Option } from "effect";
import type { HttpServerRequest } from "effect/http";

/** Who may hold the live: the owner's devices, by their addresses in the tunnel. A box is not one of them. */
export interface RoomVisitors {
	readonly owners: ReadonlySet<PrivateAddress>;
	/** What the page's address says, `10.9.0.1:7000`. */
	readonly host: string;
}

/** An address and a port, as a browser writes them. */
export const hostOf = (address: PrivateAddress, port: number): string =>
	new URL(`http://${address.includes(":") ? `[${address}]` : address}:${port}`)
		.host;

/**
 * Whether a request comes from the owner, and from this page. A site they visit elsewhere can make their browser call
 * any address, the tunnel's too: it says so in `origin`, or in `host` when it lies about its own name.
 */
export const isWelcome = (
	{ owners, host }: RoomVisitors,
	request: HttpServerRequest.HttpServerRequest,
): boolean => {
	const from = Option.getOrElse(request.remoteAddress, () => "");
	const { origin } = request.headers;
	return (
		(owners as ReadonlySet<string>).has(from) &&
		request.headers["host"] === host &&
		(origin === undefined || origin === `http://${host}`)
	);
};
