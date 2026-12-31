import type { Messages } from "#messages.ts";

const MILLISECONDS = 1000;

/** Under 10, one decimal says more; above, it is noise. */
const short = (value: number, messages: Messages): string =>
	value < 10
		? value.toFixed(1).replace(".", messages.decimalMark)
		: String(Math.floor(value));

/** `12 GB` */
export const size = (bytes: number, messages: Messages): string => {
	const units = [
		[1e9, messages.gigabytes],
		[1e6, messages.megabytes],
		[1e3, messages.kilobytes],
	] as const;
	const unit = units.find(([least]) => bytes >= least);
	return unit === undefined
		? `${Math.floor(bytes)} ${messages.bytes}`
		: `${short(bytes / unit[0], messages)} ${unit[1]}`;
};

/** `3.1 Mbit/s` */
export const rate = (bitsPerSecond: number, messages: Messages): string =>
	bitsPerSecond >= 1e6
		? `${short(bitsPerSecond / 1e6, messages)} Mbit/s`
		: `${Math.floor(bitsPerSecond / 1e3)} kbit/s`;

/** `2 h 14` */
export const span = (seconds: number, messages: Messages): string => {
	if (seconds < 60) {
		return `${Math.max(0, Math.floor(seconds))} ${messages.seconds}`;
	}
	const minutes = Math.floor(seconds / 60);
	if (minutes < 60) {
		return `${minutes} ${messages.minutes}`;
	}
	const hours = Math.floor(minutes / 60);
	return hours < 48
		? `${hours} ${messages.hours} ${String(minutes % 60).padStart(2, "0")}`
		: `${Math.floor(hours / 24)} ${messages.days}`;
};

/** `4 s ago` */
export const ago = (ms: number, nowMs: number, messages: Messages): string =>
	messages.ago.replace("{span}", span((nowMs - ms) / MILLISECONDS, messages));
