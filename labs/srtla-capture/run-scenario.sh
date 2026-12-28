#!/usr/bin/env bash
# Runs one scenario (scenarios/<name>.sh) and writes, in /out:
#   <name>.box.pcap, <name>.server.pcap   SRTLA traffic seen by the box and by the server
#   <name>.marks                          what the scenario did, and when
#   <name>.ts, <name>.srt-stats.json      video received, SRT listener statistics
#   <name>.{sent.<s>,received}.times      when each video frame was sent and delivered
#   <name>.recording                      how much of the recording arrived (RECORDING=1)
#   <name>.*.log                          every process
#
#   run-scenario <name>     one scenario
#   run-scenario --list     every scenario with its description
set -euo pipefail

readonly LAB=/opt/lab
export OUT=/out

# shellcheck source=/dev/null
for library in marks topology impairments processes recording uploads capture inject traces; do source "$LAB/lib/$library.sh"; done

if [ "${1:-}" = --list ]; then
	for file in "$LAB"/scenarios/*.sh; do
		echo "$(basename "$file" .sh): $(sed -n '1s/^# //p' "$file")"
	done
	exit 0
fi

SCENARIO=${1:-}
if [ -z "$SCENARIO" ] || [ ! -f "$LAB/scenarios/$SCENARIO.sh" ]; then
	echo "usage: run-scenario <name> | --list" >&2
	exit 2
fi
export SCENARIO
mkdir -p "$OUT"
find "$OUT" -maxdepth 1 -name "$SCENARIO.*" -delete

# Each scenario sets LINKS (how many modems to create) and defines run().
# shellcheck source=/dev/null
source "$LAB/scenarios/$SCENARIO.sh"

if [ "${NEEDS_UPLOAD:-0}" = 1 ] && ! recording_on; then
	echo "$SCENARIO needs RECORDING=1 SENDER=transport RECEIVER=transport (labs/srtla-capture/uploads.sh)" >&2
	exit 2
fi

create_namespaces
create_links "$LINKS"
start_captures
mark "scenario $SCENARIO"
run
finish_recording
stop_all
stop_captures
write_frame_digests
write_frame_times
received_bytes=$(stat -c %s "$OUT/$SCENARIO.ts" 2> /dev/null || echo 0)
echo "$received_bytes" > "$OUT/$SCENARIO.received-bytes"
# DISCARD_VIDEO=1 (the bench): keep the digests and the size, not the video.
if [ "${DISCARD_VIDEO:-0}" = 1 ]; then rm -f "$OUT/$SCENARIO.ts" "$OUT/$SCENARIO".sent.*.ts; fi
mark "done"
echo "$SCENARIO: $received_bytes bytes of video received"
