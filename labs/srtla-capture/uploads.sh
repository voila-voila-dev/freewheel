#!/usr/bin/env bash
# Runs the scenarios where the box and the server crash, restart or come late while recordings
# upload, and fails unless every recording reached the server whole.
#
#   labs/srtla-capture/uploads.sh [parallel=2]     → .cache/uploads/
#   KILLS_SEED=<n> draws random-crashes' kills again.
set -euo pipefail

lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
out="$root/.cache/uploads"
scenarios=()
for file in "$lab"/scenarios/*.sh; do
	if grep -q '^NEEDS_UPLOAD=1' "$file"; then scenarios+=("$(basename "$file" .sh)"); fi
done

rm -rf "$out"
RECEIVER=transport SENDER=transport RECORDING=1 DISCARD_VIDEO=1 CAPTURE_SNAPLEN=96 CAPTURES_DIR="$out" \
	"$lab/run-all.sh" "${1:-2}" "${scenarios[@]}"

failed=0
for scenario in "${scenarios[@]}"; do
	verdict=$(tail -n 1 "$out/$scenario.uploads" 2> /dev/null || echo "FAIL no verdict")
	echo "$scenario: $verdict"
	if [ "$verdict" != OK ]; then
		failed=1
		grep -v " netem " "$out/$scenario.marks" | tail -n 30 || true
		tail -n 40 "$out/$scenario.sender.1.log" "$out/$scenario.receiver.log" "$out/runs/$scenario.log" 2>&1 || true
	fi
done
exit "$failed"
