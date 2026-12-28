# Several recordings waiting on the box, crashes, and the verdict (M1b step 9, README "Uploads
# that survive anything"). Scenarios that need this set NEEDS_UPLOAD=1: uploads.sh runs them, a bare
# run-all.sh leaves them out.

# Says in plain words where the box's upload stands (crates/bonding-sender), mounted by run-all.sh.
readonly UPLOAD_STATUS=/opt/freewheel/freewheel-upload-status

# upload_status_path <s>: where sender s writes where its upload stands.
upload_status_path() {
	echo "$RECORDINGS_PREFIX.$1.status"
}

# add_recording <s> <name> <bytes>: one more recording, already finished, on box s.
add_recording() {
	local directory
	directory=$(recordings_directory "$1")
	mkdir -p "$directory"
	# Written aside first: a recording appears whole.
	head -c "$3" /dev/urandom > "$directory/.$2"
	mv "$directory/.$2" "$directory/$2"
	mark "recording $2 waits on box $1, $3 bytes"
}

# crash_sender <s>, crash_receiver: kill -9, as a power cut does to the program. They return once it
# is gone: its port must be free for the next start.
crash_sender() {
	in_box pkill -KILL -f "$SENDER_NAME $((6000 + $1))" || true
	while pgrep -f "$SENDER_NAME $((6000 + $1))" > /dev/null; do sleep 0.05; done
	mark "sender $1 crashed"
}

crash_receiver() {
	in_server pkill -KILL -f "$RECEIVER_PROGRAM" || true
	while pgrep -f "$RECEIVER_PROGRAM" > /dev/null; do sleep 0.05; done
	mark "receiver crashed"
}

# expect_all_safe <s> <seconds>: waits until box s says every recording is safe, then compares each
# one with the server's copies at once: the box must never say so too early. The verdict, "OK" or
# "FAIL …", is the last line of <scenario>.uploads.
expect_all_safe() {
	local sender=$1 seconds=$2
	local directory total deadline status verdict recording digest watcher
	local report="$OUT/$SCENARIO.uploads"
	# The stream's own recording, if there is one, has to be written first.
	for watcher in "${RECORDING_WATCHERS[@]}"; do wait "$watcher" || true; done
	directory=$(recordings_directory "$sender")
	total=$(find "$directory" -maxdepth 1 -type f ! -name '.*' | wc -l)
	deadline=$(($(date +%s) + seconds))
	verdict="FAIL not all safe after ${seconds}s"
	while [ "$(date +%s)" -lt "$deadline" ]; do
		status=$("$UPLOAD_STATUS" "$(upload_status_path "$sender")" || true)
		if [[ "$status" == *", all $total recordings safe on the server."* ]]; then
			verdict=OK
			break
		fi
		sleep 0.5
	done
	mark "box $sender says: $(echo "$status" | head -1)"
	echo "$status" > "$report"
	if [ "$verdict" = OK ]; then
		find "$RECORDING_COPY_DIR" -name '*.recording' -exec sha256sum {} + | cut -d' ' -f1 > "$report.copies"
		for recording in "$directory"/*; do
			digest=$(sha256sum "$recording" | cut -d' ' -f1)
			if ! grep -qx "$digest" "$report.copies"; then
				verdict="FAIL said safe, not on the server: $(basename "$recording")"
			fi
		done
		rm -f "$report.copies"
	fi
	echo "$verdict" >> "$report"
	mark "uploads: $verdict"
}
