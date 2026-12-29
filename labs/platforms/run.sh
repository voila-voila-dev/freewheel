#!/usr/bin/env bash
# What the studio sends, judged by others than us (docs/technical/plans/m2.md, step 4):
#   run.sh [seconds a platform stays down, 300 by default]
# 1. ffmpeg takes the stream and reads it back: every picture, a keyframe every 2 s, sound and picture together;
# 2. the same after 4 h 40 of live, when RTMP writes time another way;
# 3. MediaMTX, a real RTMP server, twice: one over RTMPS that stays up, one that goes down and comes back.
# Needs ffmpeg, openssl and curl. Everything stays in .cache/platforms/. Nothing leaves this machine.
set -euo pipefail

DOWN_S=${1:-300}
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
CACHE="$ROOT/.cache/platforms"
SEND="$ROOT/target/release/examples/send_test_card"

readonly VERSION=1.23.0
readonly LISTEN_PORT=19350 STEADY_PORT=19361 FAILING_PORT=19362
readonly KEY=lab-key
readonly RATE=30
# 4 h 40: RTMP's short time field ends at 4 h 39 min 37 s.
readonly JUMP_S=16800
# A try every 10 s at most, then a keyframe within 2 s; the rest is margin for a busy machine.
readonly BACK_WITHIN_S=15
# Half a picture is 17 ms. Beyond 45 ms, people start to see that sound comes early (ITU-R BT.1359).
readonly SYNC_MS=40
# Giving a picture to the platforms must take nothing next to its 33 ms. The slowest is mostly the machine's: a
# busy one can hold any program for 60 ms. Waiting for a platform would take seconds.
readonly GIVE_P99_US=5000 GIVE_SLOWEST_US=100000

FAILURES=0
SERVERS=()

check() { # <what> <command...>
	local what=$1
	shift
	if "$@"; then echo "ok    $what"; else
		echo "FAIL  $what"
		FAILURES=$((FAILURES + 1))
	fi
}

at_least() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a != "" && a + 0 >= b + 0) }'; }
at_most() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a != "" && a + 0 <= b + 0) }'; }
same() { [ "$1" = "$2" ]; }

# shellcheck disable=SC2317 # called by trap
stop_all() {
	local server
	for server in ${SERVERS[@]+"${SERVERS[@]}"}; do kill "$server" 2> /dev/null || true; done
}
trap stop_all EXIT

prepare() {
	mkdir -p "$CACHE"
	rm -rf "$CACHE/run"
	mkdir -p "$CACHE/run"
	local system sum
	case "$(uname -s)-$(uname -m)" in
		Linux-x86_64) system=linux_amd64 sum=cd82c51ba450f2a495a54e3a2780c63cfe06fc2686ef453171b71759f1c30bbc ;;
		Linux-aarch64) system=linux_arm64 sum=012019f4a4b63f3b6a0fded157ec849b0731e16a650e074ce0111f6769dbb8ef ;;
		Darwin-arm64) system=darwin_arm64 sum=b1de2d7b13fa7c902c1bbd484f8ac90ff2b53cade58b1b893192aa734914b80a ;;
		*) echo "no MediaMTX for this machine" >&2 && exit 1 ;;
	esac
	MEDIAMTX="$CACHE/mediamtx-$VERSION/mediamtx"
	if [ ! -x "$MEDIAMTX" ]; then
		curl -fsSL --retry 8 -o "$CACHE/mediamtx.tar.gz" \
			"https://github.com/bluenviron/mediamtx/releases/download/v$VERSION/mediamtx_v${VERSION}_$system.tar.gz"
		echo "$sum  $CACHE/mediamtx.tar.gz" | openssl_check
		mkdir -p "$CACHE/mediamtx-$VERSION"
		tar -xzf "$CACHE/mediamtx.tar.gz" -C "$CACHE/mediamtx-$VERSION"
		rm "$CACHE/mediamtx.tar.gz"
	fi
	openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -days 2 -subj /CN=localhost \
		-addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE \
		-keyout "$CACHE/run/server.key" -out "$CACHE/run/server.crt" 2> /dev/null
	openssl x509 -in "$CACHE/run/server.crt" -outform DER -out "$CACHE/run/server.der"
	cargo build --release --manifest-path "$ROOT/Cargo.toml" -p studio-platforms --example send_test_card
}

# openssl_check: like `sha256sum -c`, which macOS lacks.
openssl_check() {
	local sum file
	read -r sum file
	[ "$(openssl dgst -sha256 -r "$file" | cut -d' ' -f1)" = "$sum" ] || { echo "$file: wrong checksum" >&2 && exit 1; }
}

# read_back <file> <seconds sent>: what ffmpeg thinks of what was received.
read_back() {
	local file=$1 seconds=$2 errors pictures keyframes
	errors=$(ffmpeg -v error -i "$file" -f null - 2>&1 | head -5)
	check "every picture and sound decodes" same "$errors" ""
	pictures=$(ffprobe -v error -select_streams v -show_entries packet=pts_time,flags -of csv=p=0 "$file")
	# The first keyframe may be missed while connecting, and what is still in the encoder at the end is not sent.
	check "$(wc -l <<< "$pictures" | tr -d ' ') pictures in $seconds s" \
		at_least "$(wc -l <<< "$pictures")" $(((seconds - 4) * RATE))
	keyframes=$(grep -c K <<< "$pictures")
	check "$keyframes keyframes, one every 2 s" same "$keyframes" $((($(wc -l <<< "$pictures") + 2 * RATE - 1) / (2 * RATE)))
	check "1280x720, H.264 High, BT.709" same \
		"$(ffprobe -v error -select_streams v -show_entries stream=codec_name,profile,width,height,color_space -of csv=p=0 "$file")" \
		"h264,High,1280,720,bt709"
	check "AAC, 48 kHz, stereo" same \
		"$(ffprobe -v error -select_streams a -show_entries stream=codec_name,sample_rate,channels -of csv=p=0 "$file")" \
		"aac,48000,2"
}

# together <file>: the widest gap between a flash and its beep.
together() {
	local widest
	ffmpeg -v info -i "$1" -vf "negate,blackdetect=d=0.05:pix_th=0.2" -af "silencedetect=noise=-30dB:d=0.3" -f null - \
		2> "$CACHE/run/together.log"
	widest=$(tr '\r' '\n' < "$CACHE/run/together.log" | awk '
		match($0, /black_start:[0-9.]+/) { flash[++flashes] = substr($0, RSTART + 12, RLENGTH - 12) }
		match($0, /silence_end: [0-9.]+/) { beep[++beeps] = substr($0, RSTART + 13, RLENGTH - 13) }
		END {
			for (f = 1; f <= flashes; f++) {
				near = 1000
				for (b = 1; b <= beeps; b++) {
					gap = (beep[b] - flash[f]) * 1000
					if (gap * gap < near * near) near = gap
				}
				# The first and the last may have been cut in two.
				if (f > 1 && f < flashes && near * near > widest * widest) widest = near
			}
			if (flashes < 5) print ""; else printf "%.0f", widest
		}')
	check "sound ${widest:-?} ms away from the picture at worst" \
		at_most "${widest#-}" "$SYNC_MS"
}

# take <file> <send options...>: ffmpeg as the platform, for 20 s.
take() {
	local file=$1 listener
	shift
	ffmpeg -v error -y -listen 1 -i "rtmp://127.0.0.1:$LISTEN_PORT/live/$KEY" -c copy "$file" 2> "$file.log" &
	listener=$!
	SERVERS+=("$listener")
	sleep 1
	echo "rtmp://127.0.0.1:$LISTEN_PORT/live $KEY" | "$SEND" 20 "$@" > "$file.sent"
	wait "$listener" || true
}

# serve <name> <port> <encrypted: no|strict>: a MediaMTX that records what it gets, for each of its lives.
serve() {
	local directory="$CACHE/run/$1" port=$2 encrypted=$3
	mkdir -p "$directory"
	cat > "$directory/mediamtx.yml" <<- YAML
		rtsp: false
		hls: false
		webrtc: false
		srt: false
		moq: false
		rtmp: true
		rtmpEncryption: "$encrypted"
		rtmpAddress: 127.0.0.1:$port
		rtmpsAddress: 127.0.0.1:$port
		rtmpServerKey: $CACHE/run/server.key
		rtmpServerCert: $CACHE/run/server.crt
		pathDefaults:
		  record: true
		  recordPath: $directory/%path/%s-%f
		paths:
		  all_others:
	YAML
	"$MEDIAMTX" "$directory/mediamtx.yml" >> "$directory/log" 2>&1 &
	SERVER=$!
	SERVERS+=("$SERVER")
}

recordings() { find "$CACHE/run/$1" -name '*.mp4' | sort; }

# when <platform> <state> [after]: the first second it was in this state, after that one.
when() {
	awk -v platform="$1" -v state="$2" -v after="${3:-0}" \
		'$2 == "platform" && $3 == platform && index($4, state) == 1 && $1 + 0 > after + 0 { print $1; exit }' "$CACHE/run/sent"
}

outage() {
	local before=20 after=45 seconds sender failing down back again
	seconds=$((before + DOWN_S + after))
	serve steady "$STEADY_PORT" strict
	serve failing "$FAILING_PORT" no
	failing=$SERVER
	sleep 2
	printf '%s\n' "rtmps://localhost:$STEADY_PORT/live $KEY" "rtmp://127.0.0.1:$FAILING_PORT/live $KEY" |
		"$SEND" "$seconds" --certificate "$CACHE/run/server.der" > "$CACHE/run/sent" &
	sender=$!
	sleep "$before"
	kill -9 "$failing"
	sleep "$DOWN_S"
	serve failing "$FAILING_PORT" no
	wait "$sender"
	sleep 2
	cat "$CACHE/run/sent"

	down=$(when 1 Waiting)
	# The clock of the sender begins a moment after ours: the server is back at this second at the latest.
	back=$((before + DOWN_S))
	again=$(when 1 Accepted "$down")
	check "down at ${down:-?} s, back at $back s, taken again at ${again:-?} s" at_most "$again" $((back + BACK_WITHIN_S))
	check "the failing one was cut once" grep -q "^platform 1 .*interruptions=1$" "$CACHE/run/sent"
	check "the steady one lost nothing" grep -q "^platform 0 .*lost=0 interruptions=0$" "$CACHE/run/sent"
	check "the steady one had a single stream" same "$(recordings steady | wc -l | tr -d ' ')" 1
	check "the failing one had two" same "$(recordings failing | wc -l | tr -d ' ')" 2
	local slowest usual
	slowest=$(sed -n 's/^gives=.* slowest_us=\([0-9]*\) .*/\1/p' "$CACHE/run/sent")
	usual=$(sed -n 's/^gives=.* p99_us=//p' "$CACHE/run/sent")
	check "99 times out of 100, giving to both took $usual us at most" at_most "$usual" "$GIVE_P99_US"
	check "it never took more than $slowest us" at_most "$slowest" "$GIVE_SLOWEST_US"
	echo "- the steady one, over RTMPS:"
	read_back "$(recordings steady | tail -1)" "$seconds"
	together "$(recordings steady | tail -1)"
	echo "- the failing one, once back:"
	read_back "$(recordings failing | tail -1)" $((after - BACK_WITHIN_S))
	together "$(recordings failing | tail -1)"
}

prepare
echo "== ffmpeg takes the stream"
take "$CACHE/run/taken.flv"
read_back "$CACHE/run/taken.flv" 20
together "$CACHE/run/taken.flv"
echo "== After 4 h 40 of live"
take "$CACHE/run/late.flv" --jump-s "$JUMP_S"
last=$(ffprobe -v error -select_streams v -show_entries packet=dts_time -of csv=p=0 "$CACHE/run/late.flv" | tail -1)
check "time goes on past the short field: $last s" at_least "$last" $((JUMP_S + 10))
read_back "$CACHE/run/late.flv" 20
echo "== Two platforms, one down for $DOWN_S s"
outage
echo
if [ "$FAILURES" != 0 ]; then
	echo "$FAILURES failed."
	exit 1
fi
echo "All good."
