# The recording upload (M1b step 6, README "Recording upload"): while stream <s> runs, the box
# records random bytes at $RECORDING_BPS into $RECORDINGS_PREFIX.<s>/, freewheel-sender
# uploads them, and freewheel-receiver writes its copy in $RECORDING_COPY_DIR. Once the recording
# is written, a watcher compares the copy with it every $RECORDING_POLL_S until it is whole or the
# drain time is over; then <scenario>.recording says how much arrived (recording-check).
#
# Marks: "recording <s> started …", "recording <s> written <bytes> bytes" (the stream's end),
# then "recording <s> delivered" or "recording <s> drain over".

readonly RECORDINGS_PREFIX=/tmp/freewheel-box-recordings
readonly RECORDING_COPY_DIR=/tmp/freewheel-recordings
readonly RECORDING_POLL_S=0.5
# Compares the copy with the recording (crates/packet-capture), mounted by run-all.sh.
readonly RECORDING_CHECK=/opt/freewheel/recording-check
readonly BITS_PER_BYTE=8
RECORDING_WATCHERS=()

# recording_on: the run records (RECORDING=1, and our transport on both ends).
recording_on() {
	[ "$RECORDING" = 1 ] && [ "${SENDER:-upstream}" = transport ] && [ "${RECEIVER:-upstream}" = transport ]
}

# recordings_directory <s>: where the box records stream s.
recordings_directory() {
	echo "$RECORDINGS_PREFIX.$1"
}

# recording_path <s>: the recording of stream s.
recording_path() {
	echo "$(recordings_directory "$1")/recording.bin"
}

# start_recording <s> <seconds>: stream s's recording, written for <seconds>, then watched for
# the drain time ($RECORDING_DRAIN_S, or <seconds>).
start_recording() {
	local sender=$1 seconds=$2
	local path drain_s
	path=$(recording_path "$sender")
	drain_s=${RECORDING_DRAIN_S:-$seconds}
	mkdir -p "$(recordings_directory "$sender")"
	: > "$path"
	(
		head -c "$((RECORDING_BPS * seconds / BITS_PER_BYTE))" /dev/urandom |
			pv -q -L "$((RECORDING_BPS / BITS_PER_BYTE))" >> "$path"
		mark "recording $sender written $(stat -c %s "$path") bytes"
		watch_recording_copy "$sender" "$drain_s"
	) &
	RECORDING_WATCHERS+=($!)
	mark "recording $sender started at $RECORDING_BPS bit/s for ${seconds}s, drained up to ${drain_s}s"
}

# recording_copy: the server's copy, <box key or "plaintext">/<recording id>.partial, renamed
# .recording once whole (the largest, should there be several).
recording_copy() {
	# ls fails when either name has no file yet, which is not an error here.
	# shellcheck disable=SC2012 # names are hex digits
	{ ls -S "$RECORDING_COPY_DIR"/*/*.partial "$RECORDING_COPY_DIR"/*/*.recording 2> /dev/null || true; } | head -1
}

# watch_recording_copy <s> <drain seconds>: marks when the copy is whole, or that it was not
# after the drain time.
watch_recording_copy() {
	local sender=$1 drain_s=$2
	local deadline copy
	deadline=$(($(date +%s) + drain_s))
	while [ "$(date +%s)" -lt "$deadline" ]; do
		copy=$(recording_copy)
		if [ -n "$copy" ] && cmp -s "$(recording_path "$sender")" "$copy"; then
			mark "recording $sender delivered"
			return
		fi
		sleep "$RECORDING_POLL_S"
	done
	mark "recording $sender drain over"
}

# compare_recording <s>: writes how much of stream s's recording the server has into
# <scenario>.recording. The server renames a copy once, when it is whole, which may fall between
# listing it and reading it (CI 52249124719: a delivered recording read as 0 bytes). A copy no
# longer there is looked for again; one rename can spoil one look only.
compare_recording() {
	local copy look
	for look in first second; do
		copy=$(recording_copy)
		"$RECORDING_CHECK" "$(recording_path "$1")" "$copy" > "$OUT/$SCENARIO.recording" || true
		if [ -e "$copy" ]; then return; fi
		mark "recording $1: no copy to read at the $look look"
	done
}

# finish_recording: waits for the watchers (the links stay up meanwhile), then writes
# <scenario>.recording for stream 1 and removes both files.
finish_recording() {
	recording_on || return 0
	local watcher
	for watcher in "${RECORDING_WATCHERS[@]}"; do wait "$watcher" || true; done
	if [ -f "$(recording_path 1)" ]; then
		compare_recording 1
		mark "recording 1 compared: $(cat "$OUT/$SCENARIO.recording")"
	fi
	rm -rf "$RECORDINGS_PREFIX".* "$RECORDING_COPY_DIR"
}
