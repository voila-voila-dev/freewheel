#!/usr/bin/env bash
# Builds the lab and runs every scenario, a few at a time.
#
#   labs/srtla-capture/run-all.sh [parallel=4] [scenario…]                     upstream → .cache/srtla-captures/
#   RECEIVER=freewheel labs/srtla-capture/run-all.sh [parallel=4] [scenario…]  our receiver → .cache/srtla-captures-freewheel-receiver/
#   SENDER=freewheel labs/srtla-capture/run-all.sh [parallel=4] [scenario…]    our sender → .cache/srtla-captures-freewheel-sender/
#   both set to freewheel                                                     Rust ↔ Rust → .cache/srtla-captures-freewheel/
#   SENDER=irlserver: irlserver/srtla_send, from the `bench` image target   → .cache/srtla-captures-<receiver>-irlserver/
#   CAPTURES_DIR=<dir> overrides where the run goes (labs/srtla-capture/bench.sh uses it).
#   DISCARD_VIDEO=1 keeps only the frame digests and the received size; CAPTURE_SNAPLEN=<n> keeps
#   the first n bytes of each packet (scenarios may set their own).
#   RECORDING=1 (with transport/transport) uploads a recording too, at RECORDING_BPS, drained for
#   RECORDING_DRAIN_S; every FREEWHEEL_RECORDING_* variable goes to the sender and the receiver
#   (README, "Recording upload").
#   Our transport encrypts, with keys made per run; FREEWHEEL_PLAINTEXT=1 runs it in clear,
#   FREEWHEEL_CIPHER and FREEWHEEL_REPLAY_WINDOW_PACKETS go to both sides (README, "Encryption").
set -euo pipefail

lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
parallel=${1:-4}
shift || true
receiver=${RECEIVER:-upstream}
sender=${SENDER:-upstream}
case "$receiver/$sender" in
	upstream/upstream) out="$root/.cache/srtla-captures" ;;
	freewheel/upstream) out="$root/.cache/srtla-captures-freewheel-receiver" ;;
	upstream/freewheel) out="$root/.cache/srtla-captures-freewheel-sender" ;;
	*/irlserver) out="$root/.cache/srtla-captures-$receiver-irlserver" ;;
	*) out="$root/.cache/srtla-captures-freewheel" ;;
esac
out=${CAPTURES_DIR:-$out}
target=lab
if [ "$sender" = irlserver ]; then target=bench; fi
# Created here, as the runner user: the build container runs as root and would own them.
mkdir -p "$out/runs" "$root/.cache/lab-target"
# Built for Linux in the same Debian as the lab, so they run there unchanged: our receiver and
# sender, frame-times, which dates each video frame on both ends (every combination), and
# lab-encoder, against the libx264 the lab's ffmpeg already uses.
docker run --rm -v "$root:/src" -w /src -v freewheel-cargo-registry:/usr/local/cargo/registry \
	-e CARGO_TARGET_DIR=/src/.cache/lab-target rust:1.94.0-slim-trixie \
	sh -c "apt-get update -qq && apt-get install --yes -qq --no-install-recommends libx264-dev > /dev/null \
		&& cargo build --quiet --release --locked -p bonding-receiver -p bonding-sender -p freewheel-noise -p h264-encoder \
		&& cargo build --quiet --release --locked -p packet-capture --bin frame-times --bin recording-check"
mounts=(-v "$root/.cache/lab-target/release:/opt/freewheel:ro")

docker build -q --target "$target" -t "freewheel-srtla-$target" "$lab" > /dev/null
scenarios=("$@")
if [ ${#scenarios[@]} -eq 0 ]; then
	scenarios=()
	# Those about the recording upload have their own script, uploads.sh.
	for file in "$lab"/scenarios/*.sh; do
		if ! grep -q "^NEEDS_UPLOAD=1" "$file"; then scenarios+=("$(basename "$file" .sh)"); fi
	done
fi

# Recorded traces the scenarios replay (scenarios/trace-*.sh), downloaded once into .cache/traces.
readonly MAHIMAHI_TRACES=https://raw.githubusercontent.com/ravinet/mahimahi/master/traces
scenario_files=()
for scenario in "${scenarios[@]}"; do scenario_files+=("$lab/scenarios/$scenario.sh"); done
# grep finds nothing when no requested scenario replays a trace: not an error.
{ grep -ho 'mahimahi/[A-Za-z0-9.-]*' "${scenario_files[@]}" 2> /dev/null || true; } | sort -u | while read -r trace; do
	if [ ! -s "$root/.cache/traces/$trace" ]; then
		mkdir -p "$(dirname "$root/.cache/traces/$trace")"
		# GitHub answers 503 now and then: tried again for about 4 minutes.
		curl -fsSL --retry 8 "$MAHIMAHI_TRACES/${trace#mahimahi/}" -o "$root/.cache/traces/$trace"
	fi
done
mkdir -p "$root/.cache/traces"
mounts+=(-v "$root/.cache/traces:/opt/traces:ro")

# The recording's settings, and the sender's and receiver's FREEWHEEL_RECORDING_* the caller set,
# go to the lab (not the recording's path and the copies' directory: the lab sets those).
recording_variables=(-e RECORDING="${RECORDING:-0}" -e RECORDING_BPS="${RECORDING_BPS:-}" -e RECORDING_DRAIN_S="${RECORDING_DRAIN_S:-}" -e KILLS_SEED="${KILLS_SEED:-}")
# Encryption's settings (lib/processes.sh): the keys are the lab's, the rest is the caller's.
recording_variables+=(-e FREEWHEEL_PLAINTEXT="${FREEWHEEL_PLAINTEXT:-0}" -e FREEWHEEL_CIPHER="${FREEWHEEL_CIPHER:-}" -e FREEWHEEL_REPLAY_WINDOW_PACKETS="${FREEWHEEL_REPLAY_WINDOW_PACKETS:-}")
while read -r variable; do
	recording_variables+=(-e "$variable")
done < <(env | sed -n 's/^\(FREEWHEEL_RECORDING_[A-Z_]*\)=.*/\1/p' | grep -vx FREEWHEEL_RECORDING_DIR)

run_one() {
	local scenario=$1
	if docker run --rm --privileged -e RECEIVER="$receiver" -e SENDER="$sender" -e DISCARD_VIDEO="${DISCARD_VIDEO:-0}" -e CAPTURE_SNAPLEN="${CAPTURE_SNAPLEN:-0}" -e ENCODER="${ENCODER:-}" -e LAB_ENCODER_LOG_REPORTS="${LAB_ENCODER_LOG_REPORTS:-}" "${recording_variables[@]}" ${mounts[@]+"${mounts[@]}"} -v "$out:/out" "freewheel-srtla-$target" "$scenario" > "$out/runs/$scenario.log" 2>&1; then
		tail -1 "$out/runs/$scenario.log"
	else
		echo "$scenario: FAILED (see $out/runs/$scenario.log)"
	fi
}

for scenario in "${scenarios[@]}"; do
	while [ "$(jobs -rp | wc -l)" -ge "$parallel" ]; do sleep 1; done
	run_one "$scenario" &
done
wait
