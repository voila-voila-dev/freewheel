#!/usr/bin/env bash
# One scenario of run.sh, inside the lab's container: in-lab.sh <scenario>
#
#   box:    ffmpeg ─▶ srt-live-transmit ─▶ sender ─▶ links (labs/srtla-capture/lib/topology.sh)
#   server: receiver ─SRT─▶ freewheel-studio ─RTMP─▶ ffmpeg, as the platform
#
# Everything but ffmpeg's camera is started again when it ends, as systemd and the box's agent do.
set -euo pipefail

readonly LAB=/opt/lab BIN=/opt/freewheel RUN=/tmp/studio
export OUT=/out
SCENARIO=${1:?which scenario?}
export SCENARIO
# shellcheck source=/dev/null
for library in marks topology impairments; do source "$LAB/lib/$library.sh"; done

# Both ways in, side by side: freewheel is our transport, srtla the compatibility mode.
readonly -A RECEIVER_PORT=(["freewheel"]=5000 ["srtla"]=5010) STUDIO_PORT=(["freewheel"]=5002 ["srtla"]=5003)
readonly -A SENDER_PORT=(["freewheel"]=6001 ["srtla"]=6002) CAMERA_PORT=(["freewheel"]=7001 ["srtla"]=7002)
readonly -A RECEIVER=(["freewheel"]=$BIN/freewheel-receiver ["srtla"]=$BIN/bonding-receiver)
readonly -A SENDER=(["freewheel"]=$BIN/freewheel-sender ["srtla"]=$BIN/bonding-sender)
readonly PASSPHRASE=the-passphrase-of-the-lab KEY=lab-key
readonly LATENCY_MS=2000
readonly STARTED_AGAIN_AFTER_S=1

# What plans/m2.md asks for.
readonly WAITING_WITHIN_S=2 BACK_WITHIN_S=5
# Between two pictures reaching the platform, 33 ms are usual. A viewer's player holds seconds of video.
readonly LONGEST_HOLE_MS=500

FAILURES=0

check() { # <what> <command...>
	local what=$1
	shift
	if "$@"; then echo "ok    $what"; else
		echo "FAIL  $what"
		FAILURES=$((FAILURES + 1))
	fi
}

same() { [ "$1" = "$2" ]; }
at_most() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a != "" && a + 0 <= b + 0) }'; }

# dated: each line of the input with the microseconds since 1970; the studio's have them already.
dated() {
	local line
	while read -r line; do
		if [[ $line =~ ^[0-9]{16}\  ]]; then echo "$line"; else echo "$(date +%s%6N) $line"; fi
	done
}

# keep_running <log> <command...>: started again each time it ends, until the end of the scenario.
keep_running() {
	local log=$1
	shift
	while [ ! -e "$RUN/over" ]; do
		"$@" 2>&1 | dated >> "$OUT/$log" || true
		sleep "$STARTED_AGAIN_AFTER_S"
	done
}

prepare() {
	mkdir -p "$RUN/media"
	cp /opt/studio-lab/show.json /opt/studio-lab/config.json "$RUN"
	(
		umask 077
		echo "$PASSPHRASE" > "$RUN/passphrase"
		echo "$KEY" > "$RUN/key"
		"$BIN/freewheel-keygen" --force "$RUN/server.key" > /dev/null
		"$BIN/freewheel-keygen" --force "$RUN/box.key" > "$RUN/authorized"
	)
}

# platform: takes one stream after another, each in its own file, and dates each picture as it comes.
platform() {
	local number=0
	while [ ! -e "$RUN/over" ]; do
		number=$((number + 1))
		in_server ffmpeg -v error -analyzeduration 1000000 -listen 1 -i "rtmp://127.0.0.1:1935/live/$KEY" \
			-c copy -flush_packets 1 -muxdelay 0 -f mpegts - 2>> "$OUT/platform.log" |
			"$BIN/frame-times" record "$OUT/platform.$number.ts" "$OUT/platform.$number.times" || true
	done
}

start_server() {
	platform &
	keep_running studio.log in_server "$BIN/freewheel-studio" "$RUN/config.json" &
	sleep 1
}

# start_way <freewheel|srtla> <passphrase, or nothing> <link…>: its receiver, its sender, its SRT caller.
start_way() {
	local way=$1 passphrase=$2 link
	shift 2
	for link in "$@"; do link_ip "$link"; done > "$RUN/$way.links"
	FREEWHEEL_PRIVATE_KEY="$RUN/server.key" FREEWHEEL_AUTHORIZED_KEYS="$RUN/authorized" \
		keep_running "$way.receiver.log" in_server "${RECEIVER[$way]}" "${RECEIVER_PORT[$way]}" 127.0.0.1 "${STUDIO_PORT[$way]}" &
	FREEWHEEL_PRIVATE_KEY="$RUN/box.key" FREEWHEEL_SERVER_PUBLIC_KEY="$RUN/server.key.pub" \
		keep_running "$way.sender.log" in_box "${SENDER[$way]}" "${SENDER_PORT[$way]}" "$RECEIVER_IP" "${RECEIVER_PORT[$way]}" "$RUN/$way.links" &
	keep_running "$way.caller.log" in_box srt-live-transmit "udp://127.0.0.1:${CAMERA_PORT[$way]}" \
		"srt://127.0.0.1:${SENDER_PORT[$way]}?latency=$LATENCY_MS${passphrase:+&passphrase=$passphrase}" &
	mark "$way started on links $*"
}

# film <way…>: the camera, sent to each of these ways.
film() {
	local way outputs=""
	for way in "$@"; do outputs="$outputs${outputs:+|}[f=mpegts]udp://127.0.0.1:${CAMERA_PORT[$way]}?pkt_size=1316"; done
	in_box ffmpeg -v error -re -f lavfi -i testsrc2=size=1280x720:rate=30 -f lavfi -i sine=frequency=440 \
		-c:v libx264 -preset ultrafast -tune zerolatency -b:v 3M -maxrate 3M -bufsize 3M -g 60 -pix_fmt yuv420p \
		-c:a aac -b:a 128k -map 0:v -map 1:a -f tee "$outputs" 2>> "$OUT/camera.log" &
	mark "the camera films"
}

finish() {
	touch "$RUN/over"
	in_box pkill ffmpeg || true
	# The studio last sends what its encoder and the platform's queue hold.
	sleep 1
	in_server pkill -f "$BIN/freewheel-studio" || true
	sleep 2
	pkill ffmpeg || true
	pkill srt-live-transm || true
	pkill -f "$BIN/(freewheel|bonding)-(sender|receiver)" || true
	sleep 1
}

# marked <label>: when, in microseconds since 1970.
marked() { awk -v label="$*" 'index($0, " " label) == length($1) + 1 { print $1; exit }' "$OUT/$SCENARIO.marks"; }

# waiting <stream>: when the waiting scene (all white) came and went, "<from> <to>" a line, in seconds of the stream.
waiting() {
	ffmpeg -v info -copyts -i "$1" -map 0:v -vf "negate,blackdetect=d=0.2:pix_th=0.1" -f null - 2>&1 | tr '\r' '\n' |
		sed -n 's/.*black_start:\([0-9.]*\) black_end:\([0-9.]*\).*/\1 \2/p'
}

# frozen_before <stream> <second>: for how long the picture had not moved when the waiting scene was all there. The
# scene itself does not move either: that is another freeze, from this second on.
frozen_before() {
	ffmpeg -v info -copyts -i "$1" -map 0:v -vf "freezedetect=n=0.002:d=0.2" -f null - 2>&1 | tr '\r' '\n' |
		awk -v second="$2" '/freeze_start/ && $NF < second - 0.05 { start = $NF } END { print (start == "" ? "" : second - start) }'
}

# arrived <times> <second>: when the picture of this second of the stream reached the platform, in µs since 1970.
arrived() { awk -v second="$2" '$1 / 90000 >= second - 0.001 { print $2; exit }' "$1"; }

# never_stops <number>: the stream is one picture after another, without a hole, for the eyes and for the clock.
never_stops() {
	local stream="$OUT/platform.$1.ts" pictures uneven hole errors
	pictures=$(wc -l < "$OUT/platform.$1.times")
	# RTMP counts in whole milliseconds, here in 90 000ths of a second. The last pictures are left out: the platform is
	# stopped among them, and they do not travel in the order they are seen.
	uneven=$(cut -d' ' -f1 "$OUT/platform.$1.times" | sort -n | head -n -10 |
		awk 'NR > 1 && ($1 - before < 2900 || $1 - before > 3100) { uneven++ } { before = $1 } END { print uneven + 0 }')
	check "stream $1: $pictures pictures, $uneven of them not 1/30 s after the one before" same "$uneven" 0
	# The first second is ffmpeg looking at what it gets.
	hole=$(awk 'NR > 60 && $2 - before > longest { longest = $2 - before } { before = $2 } END { print int(longest / 1000) }' "$OUT/platform.$1.times")
	check "stream $1: $hole ms at most between two pictures at the platform" at_most "$hole" "$LONGEST_HOLE_MS"
	errors=$(ffmpeg -v error -i "$stream" -f null - 2>&1 | head -3)
	check "stream $1: it all decodes" same "$errors" ""
}

streams() { find "$OUT" -name 'platform.*.ts' -size +0 | wc -l; }

# waits_then_comes_back <way> <mark when the way works again>
waits_then_comes_back() {
	local scenes from to frozen_s back_us seen_us restored_us connected_us
	never_stops 1
	check "one single stream" same "$(streams)" 1
	scenes=$(waiting "$OUT/platform.1.ts")
	check "the waiting scene came once" same "$(grep -c . <<< "$scenes")" 1
	read -r from to <<< "$(head -1 <<< "$scenes")"
	frozen_s=$(frozen_before "$OUT/platform.1.ts" "${from:-0}")
	check "it came ${frozen_s} s after the last picture" at_most "$frozen_s" "$WAITING_WITHIN_S"
	seen_us=$(arrived "$OUT/platform.1.times" "${to:-0}")
	restored_us=$(marked "$2")
	back_us=$(awk -v after="$restored_us" '/ output stream shows camera$/ && $1 > after { print $1; exit }' "$OUT/studio.log")
	# The box calls again if its call was cut: its stream is back then.
	connected_us=$(awk -v after="$restored_us" '/SRT target connected/ && $1 > after { print $1; exit }' "$OUT/$1.caller.log")
	echo "      it lasted $(awk "BEGIN { print $to - $from }") s; from \"$2\" on:"
	[ -z "$connected_us" ] || echo "      the box was connected $(((connected_us - restored_us) / 1000)) ms later"
	echo "      the camera was on air $(((back_us - restored_us) / 1000)) ms later"
	echo "      the platform got its picture $(((seen_us - restored_us) / 1000)) ms later"
	# On air, not at the platform: the encoder delays the whole live alike, its last picture before the cut too.
	check "the camera is on air $(((back_us - ${connected_us:-$restored_us}) / 1000)) ms after the box's stream is back" \
		at_most $((back_us - ${connected_us:-$restored_us})) $((BACK_WITHIN_S * 1000000))
}

# start_one <way>: everything, one way in over two links, for 10 s.
start_one() {
	start_server
	start_way "$1" "$([ "$1" = freewheel ] || echo "$PASSPHRASE")" 1 2
	film "$1"
	sleep 14
}

cut_for() { # <way> <seconds>
	start_one "$1"
	cut_link 1
	cut_link 2
	sleep "$2"
	restore_link 1
	restore_link 2
	sleep 25
	finish
	waits_then_comes_back "$1" "restore link 2"
}

restart_receiver() { # <way>
	start_one "$1"
	pkill -9 -f "${RECEIVER[$1]}"
	mark "receiver killed"
	sleep 25
	finish
	waits_then_comes_back "$1" "receiver killed"
}

# A tunnel: 6 s without any link.
scenario_tunnel_freewheel() { cut_for freewheel 6; }
scenario_tunnel_srtla() { cut_for srtla 6; }
# A dead zone: 25 s without any link. SRTLA's sender gives up after 10 s, and is started again.
scenario_dead_zone_freewheel() { cut_for freewheel 25; }
scenario_dead_zone_srtla() { cut_for srtla 25; }
# The server's receiver is killed and started again.
scenario_receiver_restart_freewheel() { restart_receiver freewheel; }
scenario_receiver_restart_srtla() { restart_receiver srtla; }

# on_air_through: the way whose pictures are on air.
on_air_through() { sed -n 's/^[0-9]* camera bike through //p' "$OUT/studio.log" | tail -1; }

# Both ways at once: the one on air is cut, the other takes over.
scenario_both_ways() {
	start_server
	start_way freewheel "" 1 2
	start_way srtla "$PASSPHRASE" 3 4
	film freewheel srtla
	sleep 14
	# The first that came is on air, whichever it is.
	local first other links
	first=$(on_air_through)
	if [ "$first" = freewheel ]; then other=srtla links="1 2"; else other=freewheel links="3 4"; fi
	for link in $links; do cut_link "$link"; done
	sleep 15
	finish
	never_stops 1
	check "one single stream" same "$(streams)" 1
	check "no waiting scene" same "$(waiting "$OUT/platform.1.ts")" ""
	check "the camera went from one way to the other, $first then $other" same \
		"$(sed -n 's/^[0-9]* camera bike //p' "$OUT/studio.log" | tr '\n' ' ')" "away through $first through $other "
}

# A stranger, or a mistake: SRTLA lets anybody in, the studio does not.
scenario_wrong_passphrase() {
	start_server
	start_way srtla a-wrong-passphrase 1 2
	film srtla
	sleep 15
	finish
	check "no live" same "$(grep -c ' studio live$' "$OUT/studio.log" || true)" 0
	check "nothing reached the platform" same "$(streams)" 0
	check "the caller was there, and refused" grep -qiE "reject|refused|BADSECRET|wrong password" "$OUT/srtla.caller.log"
}

# The studio itself is killed in the middle of a live.
scenario_studio_crash() {
	start_one freewheel
	in_server pkill -9 -f "$BIN/freewheel-studio"
	mark "studio killed"
	sleep 25
	finish
	never_stops 1
	never_stops 2
	check "two streams" same "$(streams)" 2
	local killed_us again_us camera_us
	killed_us=$(marked "studio killed")
	again_us=$(head -1 "$OUT/platform.2.times" | cut -d' ' -f2)
	camera_us=$(awk -v after="$killed_us" '/ output stream shows camera$/ && $1 > after { print $1; exit }' "$OUT/studio.log")
	echo "      killed, the studio was on air again $(((again_us - killed_us) / 1000)) ms later"
	echo "      and the camera $(((camera_us - killed_us) / 1000)) ms later"
	check "on air again within 10 s" at_most $((again_us - killed_us)) 10000000
	check "the camera is back" test -n "$camera_us"
}

create_namespaces
create_links 4
prepare
if ! declare -F "scenario_${SCENARIO//-/_}" > /dev/null; then
	echo "no scenario $SCENARIO" >&2
	exit 2
fi
"scenario_${SCENARIO//-/_}"
if grep -q " studio late by " "$OUT/studio.log"; then grep " studio late by " "$OUT/studio.log"; fi
[ "$FAILURES" = 0 ]
