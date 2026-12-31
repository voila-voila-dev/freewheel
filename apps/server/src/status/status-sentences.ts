import type { UploadStatus } from "@freewheel/domain/telemetry/value-objects/upload-status";

export interface BoxNews {
	readonly box: string;
	readonly lastNewsMs: number;
	readonly lastPositionMs: number | null;
	readonly upload: UploadStatus | null;
}

export interface ServerStatus {
	readonly nowMs: number;
	readonly boxes: ReadonlyArray<BoxNews>;
	readonly freeBytes: number;
}

const BOX_NAME_LETTERS = 9;
const UNITS: ReadonlyArray<readonly [number, string]> = [
	[1e9, "GB"],
	[1e6, "MB"],
	[1e3, "kB"],
];

const size = (bytes: number): string => {
	const [unit, name] = UNITS.find(([least]) => bytes >= least) ?? [1, "bytes"];
	const value = bytes / unit;
	return `${value < 10 && unit > 1 ? value.toFixed(1) : Math.floor(value)} ${name}`;
};

const span = (seconds: number): string => {
	if (seconds < 60) {
		return `${Math.max(0, Math.floor(seconds))} s`;
	}
	const minutes = Math.floor(seconds / 60);
	if (minutes < 60) {
		return `${minutes} min`;
	}
	const hours = Math.floor(minutes / 60);
	return hours < 48
		? `${hours} h ${String(minutes % 60).padStart(2, "0")}`
		: `${Math.floor(hours / 24)} days`;
};

const recordings = (upload: UploadStatus | null): string => {
	if (upload === null) {
		return "the box's sender is not running";
	}
	if (upload.total_recordings === 0) {
		return "none";
	}
	if (upload.safe_recordings === upload.total_recordings) {
		return `all ${upload.total_recordings} safe`;
	}
	const left = `${upload.safe_recordings} of ${upload.total_recordings} safe, ${size(upload.total_bytes - upload.safe_bytes)} left`;
	switch (upload.upload) {
		case "uploading":
			return upload.remaining_s === null
				? left
				: `${left}, about ${span(upload.remaining_s)}`;
		case "server_disk_full":
			return `${left}, the server's disk is full`;
		case "server_refuses":
			return `${left}, the server takes no recordings`;
		default:
			return `${left}, waiting for a connection`;
	}
};

/** Where all of it stands, in plain words. Never where the rider is. */
export const statusSentences = (status: ServerStatus): string => {
	const ago = (ms: number) => `${span((status.nowMs - ms) / 1000)} ago`;
	const lines = status.boxes.flatMap((news) => [
		`Box ${news.box.slice(0, BOX_NAME_LETTERS)}: last news ${ago(news.lastNewsMs)}`,
		`  Recordings: ${recordings(news.upload)}`,
		`  Last position: ${news.lastPositionMs === null ? "none yet" : ago(news.lastPositionMs)}`,
	]);
	return [
		...(lines.length === 0 ? ["No news from any box yet"] : lines),
		`Server: ${size(status.freeBytes)} free`,
		"",
	].join("\n");
};
