import { useEffect, useState } from "react";
import type { RoomLink } from "#/control-room/room-link.ts";

const TRY_AGAIN_AFTER_MS = 1000;

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Whether somebody looks at the page: a phone in a pocket downloads nothing. */
const useIsLookedAt = (): boolean => {
	const [isLookedAt, setIsLookedAt] = useState(true);
	useEffect(() => {
		const look = () => setIsLookedAt(!document.hidden);
		look();
		document.addEventListener("visibilitychange", look);
		return () => document.removeEventListener("visibilitychange", look);
	}, []);
	return isLookedAt;
};

/**
 * The last preview of `outputs/<id>` or `cameras/<id>`, as an address for an image; `null` without one. The next is
 * asked for once the last is there: a slow connection gets fewer of them, never old ones.
 */
export const usePreview = (
	link: RoomLink,
	name: string,
	isWanted: boolean,
): string | null => {
	const [address, setAddress] = useState<string | null>(null);
	const isLookedAt = useIsLookedAt();
	useEffect(() => {
		if (!isWanted || !isLookedAt) {
			return;
		}
		const leaving = new AbortController();
		let shown: string | null = null;
		const show = (picture: Blob | null) => {
			const before = shown;
			shown = picture === null ? null : URL.createObjectURL(picture);
			setAddress(shown);
			if (before !== null) {
				URL.revokeObjectURL(before);
			}
		};
		const follow = async () => {
			let last = 0;
			while (!leaving.signal.aborted) {
				try {
					const preview = await link.preview(name, last, leaving.signal);
					last = preview?.number ?? last;
					show(preview?.picture ?? null);
				} catch {
					if (!leaving.signal.aborted) {
						show(null);
						await wait(TRY_AGAIN_AFTER_MS);
					}
				}
			}
			show(null);
		};
		void follow();
		return () => leaving.abort();
	}, [link, name, isWanted, isLookedAt]);
	return address;
};
