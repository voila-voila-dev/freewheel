#!/usr/bin/env bash
# What the studio's video would cost on this machine (docs/technical/plans/m2.md, step 1):
#   bench.sh [damage seeds, 200 by default]
# 1. each decoder (crates/codec-bench) on H.265 and H.264 1080p30 as a box sends them, against ffmpeg's pictures;
# 2. the same decoders on damaged streams: crashes, hangs, and whether the next keyframe repairs;
# 3. libx264's presets at the studio's bitrate;
# 4. a scene of four layers and its sound, by the studio's own composition.
# Needs ffmpeg (with libx264 and libx265), x264, curl and GNU time. Everything stays in .cache/codecs/.
# It measures and judges nothing: a decoder that fails is a result, written in the report.
set -euo pipefail

SEEDS=${1:-200}
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
CACHE="$ROOT/.cache/codecs"
REPORT="$CACHE/report.md"
BIN="$ROOT/target/release"

# A camera moving along trees, by SVT: detail and motion everywhere, as from a bike. Its first 300
# pictures, played at 30 a second. A Y4M picture is "FRAME\n" then its bytes.
readonly CLIP_URL=https://media.xiph.org/video/derf/y4m/park_joy_1080p50.y4m
readonly PICTURES=300 FPS=30 WIDTH=1920 HEIGHT=1080
readonly PICTURE_BYTES=$((6 + WIDTH * HEIGHT * 3 / 2))
readonly HEADER_BYTES=100 # more than the header: the cut falls inside picture 301
# A keyframe every 2 s, as the studio's own output.
readonly KEYINT=60
# What a box may send, and what the studio sends.
readonly INPUT_KBPS="6000 12000"
readonly OUTPUT_KBPS=6000
readonly DAMAGE_KBPS=1000
readonly DAMAGE_TIMEOUT_S=60
readonly DAMAGE_MEMORY_KB=4000000
readonly PRESETS="ultrafast superfast veryfast faster fast"

say() { echo "$*" | tee -a "$REPORT"; }

# encode <h264|h265> <kbit/s> <size> <output>: like a box's hardware encoder, one reference picture, no
# B-frame, constant bitrate, parameter sets and a delimiter with each keyframe and picture.
encode() {
	local codec=$1 kbps=$2 size=$3 output=$4
	local rate="bitrate=$kbps:vbv-maxrate=$kbps:vbv-bufsize=$kbps"
	local shape="keyint=$KEYINT:min-keyint=$KEYINT:scenecut=0:bframes=0:ref=1:aud=1:repeat-headers=1"
	local encoder=(-c:v libx265 -preset fast -x265-params "$rate:$shape:log-level=error" -f hevc)
	[ "$codec" = h264 ] && encoder=(-c:v libx264 -preset fast -x264-params "$rate:$shape" -f h264)
	ffmpeg -v error -y -i "$CACHE/clip.y4m" -vf "scale=$size" -pix_fmt yuv420p "${encoder[@]}" "$output"
}

# reference <stream> <output.yuv>: what ffmpeg decodes from it.
reference() {
	ffmpeg -v error -y -i "$1" -f rawvideo -pix_fmt yuv420p -fps_mode passthrough "$2"
}

decoders_of() {
	if [ "$1" = h265 ]; then echo rusty_h265; else echo rusty_h264; fi
}

# field <name> <line>: the value of name=value.
field() { sed -E "s/.*(^| )$1=([^ ]*).*/\2/" <<< "$2"; }

prepare() {
	mkdir -p "$CACHE"
	: > "$REPORT"
	if [ ! -s "$CACHE/clip.y4m" ]; then
		curl -fsSL --retry 8 -r "0-$((HEADER_BYTES + PICTURES * PICTURE_BYTES))" "$CLIP_URL" -o "$CACHE/clip.part"
		ffmpeg -v error -y -r "$FPS" -i "$CACHE/clip.part" -frames:v "$PICTURES" -pix_fmt yuv420p "$CACHE/clip.y4m"
		rm "$CACHE/clip.part"
	fi
	cargo build --release --manifest-path "$ROOT/Cargo.toml" -p codec-bench
}

measure_decoders() {
	say "### Decoding 1080p30, one thread"
	say ""
	say "| Stream | Decoder | CPU per second of video | Per picture, p50 / p99 / max | Same pictures as ffmpeg |"
	say "|---|---|---|---|---|"
	local codec kbps stream name line status user system
	for codec in h265 h264; do
		for kbps in $INPUT_KBPS; do
			stream="$CACHE/$codec-$kbps.$codec"
			encode "$codec" "$kbps" "$WIDTH:$HEIGHT" "$stream"
			reference "$stream" "$CACHE/reference.yuv"
			# ffmpeg itself, for scale: same thread count, its pictures thrown away.
			/usr/bin/time -f "%U %S" -o "$CACHE/time" ffmpeg -v error -threads 1 -i "$stream" -f null -
			read -r user system < "$CACHE/time"
			say "| $codec $kbps kbit/s | ffmpeg, for scale | $(awk -v s="$user $system" -v v="$((PICTURES / FPS))" 'BEGIN { split(s, t); printf "%.0f ms", (t[1] + t[2]) * 1000 / v }') | – | – |"
			for name in $(decoders_of "$codec"); do
				status=0
				line=$("$BIN/measure-decoder" "$name" "$stream" "$CACHE/reference.yuv" "$FPS") || status=$?
				if [ -z "$line" ]; then
					say "| $codec $kbps kbit/s | $name | – | – | failed (exit $status) |"
					continue
				fi
				say "| $codec $kbps kbit/s | $name | $(field cpu_ms_per_s "$line") ms | $(field p50_ms "$line") / $(field p99_ms "$line") / $(field max_ms "$line") ms | $([ "$status" = 0 ] && echo "yes, all $(field pictures "$line")" || echo "**no**: $(field different "$line") differ, $(field missing "$line") missing, $(field errors "$line") errors") |"
			done
		done
	done
	say ""
}

# damage_once <decoder> <stream> <reference> <seed>: one word, how it went.
damage_once() {
	local status=0
	(
		ulimit -v "$DAMAGE_MEMORY_KB" -c 0
		exec timeout "$DAMAGE_TIMEOUT_S" "$BIN/damage-decoder" "$1" "$2" "$3" "$4" "$KEYINT"
	) > /dev/null 2>&1 || status=$?
	case $status in
		0) echo repaired ;;
		1) echo "lasting seed $4" ;;
		124) echo "hung seed $4" ;;
		*) echo "crashed seed $4 exit $status" ;;
	esac
}

measure_damage() {
	say "### Damaged streams, $SEEDS seeds"
	say ""
	say "One access unit in four lost, cut, holed, flipped or repeated; the last two seconds are clean and start at a keyframe."
	say ""
	say "| Decoder | Crashes | Hangs | Pictures right again after the next keyframe | First seeds that went wrong |"
	say "|---|---|---|---|---|"
	export -f damage_once
	export BIN KEYINT DAMAGE_TIMEOUT_S DAMAGE_MEMORY_KB
	local codec stream name results
	for codec in h265 h264; do
		stream="$CACHE/damage.$codec"
		encode "$codec" "$DAMAGE_KBPS" 640:360 "$stream"
		reference "$stream" "$CACHE/damage-$codec.yuv"
		for name in $(decoders_of "$codec"); do
			results="$CACHE/damage-$name.txt"
			seq "$SEEDS" | xargs -P "$(nproc)" -I{} bash -c 'damage_once "$@"' _ "$name" "$stream" "$CACHE/damage-$codec.yuv" {} > "$results"
			say "| $name | $(grep -c ^crashed "$results" || true) | $(grep -c ^hung "$results" || true) | $(grep -c ^repaired "$results" || true) of $SEEDS | $(grep -v ^repaired "$results" | sort -t' ' -k3n | head -3 | paste -sd, - || true) |"
		done
	done
	say ""
}

measure_encoder() {
	say "### Encoding 1080p30 at $OUTPUT_KBPS kbit/s, libx264, 4 threads"
	say ""
	say "| Preset | CPU per second of video | Speed | Memory | Likeness (SSIM, 1 = identical) |"
	say "|---|---|---|---|---|"
	local preset user system wall memory ssim
	for preset in $PRESETS; do
		/usr/bin/time -f "%U %S %e %M" -o "$CACHE/time" x264 --quiet --no-progress --preset "$preset" \
			--threads 4 --keyint "$KEYINT" --bitrate "$OUTPUT_KBPS" --vbv-maxrate "$OUTPUT_KBPS" --vbv-bufsize "$OUTPUT_KBPS" \
			-o "$CACHE/output.h264" "$CACHE/clip.y4m"
		read -r user system wall memory < "$CACHE/time"
		ssim=$(ffmpeg -hide_banner -r "$FPS" -i "$CACHE/output.h264" -r "$FPS" -i "$CACHE/clip.y4m" -lavfi ssim -f null - 2>&1 | sed -nE 's/.*All:([0-9.]+).*/\1/p')
		say "| $preset | $(awk -v u="$user" -v s="$system" -v v="$((PICTURES / FPS))" 'BEGIN { printf "%.0f ms", (u + s) * 1000 / v }') | $(awk -v w="$wall" -v v="$((PICTURES / FPS))" 'BEGIN { printf "%.1f× real time", v / w }') | $((memory / 1024)) MB | $ssim |"
	done
	say ""
}

measure_composition() {
	say "### Composing 1080p30, four layers, one thread"
	say ""
	say "| Camera | CPU per second of video | Per picture, p50 / p99 |"
	say "|---|---|---|"
	local line
	while read -r line; do
		say "| $(field camera "$line") | $(field cpu_ms_per_s "$line") ms | $(field p50_ms "$line") / $(field p99_ms "$line") ms |"
	done < <("$BIN/measure-composition")
	say ""
}

prepare
say "## Codecs on $(uname -m), $(sed -nE 's/^(model name|Model name)[^:]*: *//p' <(lscpu; cat /proc/cpuinfo) | head -1), $(nproc) CPUs"
say ""
say "$(ffmpeg -version | head -1 | cut -d' ' -f1-3); 100 ms of CPU per second of video = 10 % of one CPU."
say ""
measure_decoders
measure_encoder
measure_composition
measure_damage
