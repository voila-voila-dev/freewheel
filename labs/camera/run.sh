#!/usr/bin/env bash
# What a camera sends over SRT, as the studio receives it (docs/technical/plans/m2.md, step 5). The caller is ffmpeg
# with libsrt, the reference: every picture must arrive as it was sent, to the byte.
#   run.sh
# Needs an ffmpeg that speaks SRT; without one (Homebrew's), the lab's image (labs/srtla-capture) stands in.
# Everything stays in .cache/camera/. Nothing leaves this machine.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RUN="$ROOT/.cache/camera/run"
RECEIVE="$ROOT/target/release/examples/receive_srt"
RELAY="$ROOT/target/release/examples/lossy_relay"

readonly SECONDS_SENT=12 RATE=30
readonly LAB_IMAGE=freewheel-srtla-lab:latest
readonly SECRET="a long secret" SECRET_IN_URL="a%20long%20secret"
readonly LATENCY_S=2
# ffmpeg does not wait, when it ends, for its last datagrams to be sent or sent again: what it sent in its last
# moments may be missing without it being our doing.
readonly LAST_PICTURES=30

FAILURES=0
PORT=7000
STARTED=()

check() { # <what> <command...>
	local what=$1
	shift
	if "$@"; then echo "ok    $what"; else
		echo "FAIL  $what"
		FAILURES=$((FAILURES + 1))
	fi
}

same() { [ "$1" = "$2" ]; }

stop_all() {
	local started
	for started in ${STARTED[@]+"${STARTED[@]}"}; do
		kill "$started" 2> /dev/null || true
		wait "$started" 2> /dev/null || true
	done
	STARTED=()
}
trap stop_all EXIT

# call <port> <options>: ffmpeg sends the clip, at the speed of a live.
call() {
	local url="mode=caller&pkt_size=1316&latency=$((LATENCY_S * 1000000))$2"
	local -a send=(-v error -re -i)
	if ffmpeg -v quiet -protocols | grep -qx ' *srt'; then
		ffmpeg "${send[@]}" "$RUN/sent.ts" -c copy -f mpegts "srt://127.0.0.1:$1?$url"
	else
		docker run --rm -v "$RUN:/run/lab:ro" --entrypoint ffmpeg "$LAB_IMAGE" \
			"${send[@]}" /run/lab/sent.ts -c copy -f mpegts "srt://host.docker.internal:$1?$url"
	fi
}

# pictures <file>: one line for each, its size and what it holds.
pictures() {
	ffprobe -v quiet -select_streams v -show_packets -show_data_hash sha256 \
		-show_entries packet=size,data_hash -of csv=p=0 "$1" | cut -d, -f1,2
}

# receive <name> <passphrase, or nothing> <url options> <percent lost>
receive() {
	local name=$1 passphrase=$2 options=$3 percent_lost=$4 to
	PORT=$((PORT + 2))
	to=$PORT
	"$RECEIVE" "0.0.0.0:$PORT" "$RUN/$name.ts" ${passphrase:+"$passphrase"} > "$RUN/$name.log" 2>&1 &
	STARTED+=("$!")
	if [ "$percent_lost" != 0 ]; then
		to=$((PORT + 1))
		"$RELAY" "0.0.0.0:$to" "127.0.0.1:$PORT" "$percent_lost" &
		STARTED+=("$!")
	fi
	sleep 1
	call "$to" "$options" 2> "$RUN/$name.caller.log" || true
	sleep $((LATENCY_S + 2))
	stop_all
}

# arrives <name> <passphrase> <url options> <percent lost>
arrives() {
	local missing
	receive "$@"
	pictures "$RUN/$1.ts" | sort > "$RUN/$1.pictures"
	missing=$(head -n $((SECONDS_SENT * RATE - LAST_PICTURES)) "$RUN/sent.pictures" | sort | comm -23 - "$RUN/$1.pictures" | wc -l | tr -d ' ')
	check "$1: $missing pictures not as they were sent" same "$missing" 0
	check "$1: one stream" same "$(grep -c '^arrived' "$RUN/$1.log")" 1
}

# refused <name> <passphrase> <url options> <what the caller is told>
refused() {
	receive "$1" "$2" "$3" 0
	check "$1: nobody came in" same "$(cat "$RUN/$1.log")" ""
	check "$1: the caller knows why" grep -q "$4" "$RUN/$1.caller.log"
}

rm -rf "$RUN"
mkdir -p "$RUN"
cargo build --release --manifest-path "$ROOT/Cargo.toml" -p studio-input --examples
ffmpeg -v error -f lavfi -i "testsrc2=size=1280x720:rate=$RATE" -f lavfi -i "sine=frequency=440:sample_rate=48000" \
	-t "$SECONDS_SENT" -c:v mpeg2video -b:v 5M -g "$RATE" -c:a aac -f mpegts "$RUN/sent.ts"
pictures "$RUN/sent.ts" > "$RUN/sent.pictures"
check "$(wc -l < "$RUN/sent.pictures" | tr -d ' ') pictures to send" same \
	"$(sort -u "$RUN/sent.pictures" | wc -l | tr -d ' ')" $((SECONDS_SENT * RATE))

arrives clear "" "" 0
arrives encrypted "$SECRET" "&passphrase=$SECRET_IN_URL&pbkeylen=32" 0
# Heavier losses are for the tests, on a simulated clock: here, a machine that freezes for a second adds its own.
arrives lossy "$SECRET" "&passphrase=$SECRET_IN_URL" 10
refused wrong-passphrase "$SECRET" "&passphrase=another%20secret" BADSECRET
refused no-passphrase "$SECRET" "" UNSECURE
refused unwanted-passphrase "" "&passphrase=$SECRET_IN_URL" UNSECURE

echo
if [ "$FAILURES" != 0 ]; then
	echo "$FAILURES failed."
	exit 1
fi
echo "All good."
