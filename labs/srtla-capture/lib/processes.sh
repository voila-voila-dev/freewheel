# Starting and stopping the SRT stream, the sender and the receiver.
#
#   box:    ffmpeg ─udp:700<s>─▶ srt-live-transmit ─▶ sender :600<s> ─▶ links
#   server: receiver :5000 ─▶ srt-live-transmit listener :5002 ─▶ <scenario>.ts
#
# RECEIVER=upstream (default) runs upstream srtla_rec; RECEIVER=freewheel runs our
# bonding-receiver. SENDER=upstream (default) runs upstream srtla_send; SENDER=freewheel runs our
# bonding-sender; SENDER=irlserver runs irlserver/srtla_send (bench image only). RECEIVER=transport
# and SENDER=transport run our own transport (M1b candidate: freewheel-receiver, freewheel-sender),
# which only talk to each other. run-all.sh builds ours and mounts them at /opt/freewheel. Same
# command lines.

readonly SRTLA=/opt/srtla
case "${SENDER:-upstream}" in
	upstream) readonly SENDER_PROGRAM=$SRTLA/srtla_send ;;
	freewheel) readonly SENDER_PROGRAM=/opt/freewheel/bonding-sender ;;
	irlserver) readonly SENDER_PROGRAM=/opt/irlserver/srtla_send ;;
	transport) readonly SENDER_PROGRAM=/opt/freewheel/freewheel-sender ;;
	quic) readonly SENDER_PROGRAM=/opt/freewheel/quic-sender ;;
	*)
		echo "unknown SENDER=$SENDER (upstream, freewheel, irlserver, transport or quic)" >&2
		exit 2
		;;
esac
# What pkill -f matches: the program name followed by its listen port.
SENDER_NAME=$(basename "$SENDER_PROGRAM")
readonly SENDER_NAME
case "${RECEIVER:-upstream}" in
	upstream) readonly RECEIVER_PROGRAM=$SRTLA/srtla_rec ;;
	freewheel) readonly RECEIVER_PROGRAM=/opt/freewheel/bonding-receiver ;;
	transport) readonly RECEIVER_PROGRAM=/opt/freewheel/freewheel-receiver ;;
	quic) readonly RECEIVER_PROGRAM=/opt/freewheel/quic-receiver ;;
	*)
		echo "unknown RECEIVER=$RECEIVER (upstream, freewheel, transport or quic)" >&2
		exit 2
		;;
esac
# ENCODER=fixed: ffmpeg's libx264 at $BITRATE, whatever the links do. ENCODER=adaptive (the
# default with SENDER=transport, M1b step 5): our lab-encoder (crates/h264-encoder), whose bitrate
# follows the capacity reports freewheel-sender sends to $CAPACITY_SOCKET_PREFIX.<s>.sock, with
# $BITRATE as its ceiling. Either way ffmpeg makes the test pattern, the audio and the MPEG-TS. LAB_ENCODER_LOG_REPORTS=1 also marks every report.
case "${SENDER:-upstream}" in
	transport | quic) ENCODER=${ENCODER:-adaptive} ;;
	*) ENCODER=${ENCODER:-fixed} ;;
esac
case "$ENCODER" in
	fixed | adaptive) readonly ENCODER ;;
	*)
		echo "unknown ENCODER=$ENCODER (fixed or adaptive)" >&2
		exit 2
		;;
esac
readonly LAB_ENCODER=/opt/freewheel/lab-encoder
readonly CAPACITY_SOCKET_PREFIX=/tmp/freewheel-capacity
readonly AUDIO_FIFO_PREFIX=/tmp/freewheel-audio
# The test tone, AAC at 44.1 kHz (1024 samples a frame), with either encoder.
readonly AUDIO_BPS=128000
# Dates each video frame on both ends (crates/packet-capture, `frame-times`), mounted by run-all.sh.
readonly FRAME_TIMES=/opt/freewheel/frame-times
readonly STREAM_PORT_BASE=7000
readonly SRTLA_PORT=5000
readonly SRT_LISTENER_PORT=5002
readonly SRT_LATENCY_MS=2000
BITRATE=${BITRATE:-3M}
# The recording upload (M1b step 6, README "Recording upload"): RECORDING=1 makes the box record a
# file growing at RECORDING_BPS while the stream runs, which freewheel-sender uploads and
# freewheel-receiver writes back; then the links stay up for RECORDING_DRAIN_S (empty: as long as
# the stream ran) or until the copy is whole. Only with SENDER=transport RECEIVER=transport; a
# scenario may set RECORDING=0 to opt out. Off by default: a bare run is as before.
RECORDING=${RECORDING:-0}
RECORDING_BPS=${RECORDING_BPS:-6000000}
RECORDING_DRAIN_S=${RECORDING_DRAIN_S:-}
case "$RECORDING" in
	0 | 1) ;;
	*)
		echo "unknown RECORDING=$RECORDING (0 or 1)" >&2
		exit 2
		;;
esac
case "$RECORDING_BPS$RECORDING_DRAIN_S" in
	*[!0-9]*)
		echo "RECORDING_BPS=$RECORDING_BPS, RECORDING_DRAIN_S=$RECORDING_DRAIN_S: whole numbers (bit/s, seconds)" >&2
		exit 2
		;;
esac

# Encryption (M1b step 7, README "Encryption"): our transport encrypts by default. Each run makes a
# server key and one key per sender (freewheel-keygen, in $KEYS_DIR), lists the senders' public
# keys for the receiver, and gives each side its files; FREEWHEEL_PLAINTEXT=1 runs both in clear,
# FREEWHEEL_CIPHER and FREEWHEEL_REPLAY_WINDOW_PACKETS pass through. A bare run needs nothing.
readonly KEYGEN=/opt/freewheel/freewheel-keygen
readonly KEYS_DIR=/tmp/freewheel-keys
# Senders a scenario may start (two-senders.sh starts two): each gets its key, all are authorised.
readonly MAX_SENDERS=4
FREEWHEEL_PLAINTEXT=${FREEWHEEL_PLAINTEXT:-0}
case "$FREEWHEEL_PLAINTEXT" in
	0 | 1) ;;
	*)
		echo "unknown FREEWHEEL_PLAINTEXT=$FREEWHEEL_PLAINTEXT (0 or 1)" >&2
		exit 2
		;;
esac
FREEWHEEL_CIPHER=${FREEWHEEL_CIPHER:-}
FREEWHEEL_REPLAY_WINDOW_PACKETS=${FREEWHEEL_REPLAY_WINDOW_PACKETS:-}

# M1b step 8, a measurement only (docs/technical/plans/m1b-step-8.md): SENDER=quic and
# RECEIVER=quic run the Multipath QUIC candidate (crates/quic-candidate, noq as it is), which only
# talk to each other. Same keys as ours, made by quic-keygen: TLS raw public keys, the server's
# pinned by each box, the boxes' listed for the server. Its handshake leaves on the box's default
# route, which start_sender points at the sender's first link (the lab has none otherwise).
readonly QUIC_KEYGEN=/opt/freewheel/quic-keygen
readonly QUIC_KEYS_DIR=/tmp/quic-keys

# make_quic_keys: the run's QUIC keys, once.
make_quic_keys() {
	if [ -s "$QUIC_KEYS_DIR/authorized" ]; then return; fi
	mkdir -p "$QUIC_KEYS_DIR"
	"$QUIC_KEYGEN" --force "$QUIC_KEYS_DIR/server.key" > /dev/null
	: > "$QUIC_KEYS_DIR/authorized.new"
	for sender in $(seq 1 "$MAX_SENDERS"); do
		echo "$("$QUIC_KEYGEN" --force "$QUIC_KEYS_DIR/box.$sender.key") sender-$sender" >> "$QUIC_KEYS_DIR/authorized.new"
	done
	mv "$QUIC_KEYS_DIR/authorized.new" "$QUIC_KEYS_DIR/authorized"
	mark "QUIC keys made"
}

# make_keys: the run's keys, once (the receiver and every sender share $KEYS_DIR).
make_keys() {
	if [ -s "$KEYS_DIR/authorized" ]; then return; fi
	mkdir -p "$KEYS_DIR"
	"$KEYGEN" --force "$KEYS_DIR/server.key" > /dev/null
	: > "$KEYS_DIR/authorized.new"
	for sender in $(seq 1 "$MAX_SENDERS"); do
		echo "$("$KEYGEN" --force "$KEYS_DIR/box.$sender.key") sender-$sender" >> "$KEYS_DIR/authorized.new"
	done
	mv "$KEYS_DIR/authorized.new" "$KEYS_DIR/authorized"
	mark "keys made"
}

# The listener's output goes through frame-times (when mounted), which appends it to
# <scenario>.ts and dates each frame as it is delivered: <scenario>.received.times.
start_srt_listener() {
	if [ -x "$FRAME_TIMES" ]; then
		in_server srt-live-transmit -q -s:1000 -pf:json -f -statsout:"$OUT/$SCENARIO.srt-stats.json" \
			"srt://127.0.0.1:$SRT_LISTENER_PORT?mode=listener&lossmaxttl=40&latency=$SRT_LATENCY_MS" \
			"file://con" 2>> "$OUT/$SCENARIO.srt-listener.log" |
			"$FRAME_TIMES" record "$OUT/$SCENARIO.ts" "$OUT/$SCENARIO.received.times" &
	else
		in_server srt-live-transmit -q -s:1000 -pf:json -f -statsout:"$OUT/$SCENARIO.srt-stats.json" \
			"srt://127.0.0.1:$SRT_LISTENER_PORT?mode=listener&lossmaxttl=40&latency=$SRT_LATENCY_MS" \
			"file://con" >> "$OUT/$SCENARIO.ts" 2>> "$OUT/$SCENARIO.srt-listener.log" &
	fi
	sleep 0.5
}

stop_srt_listener() {
	in_server pkill -f "mode=listener" || true
	mark "SRT listener stopped"
}

start_receiver() {
	local copies="" private_key="" authorized=""
	if recording_on; then copies=$RECORDING_COPY_DIR; fi
	if [ "${RECEIVER:-upstream}" = transport ] && [ "$FREEWHEEL_PLAINTEXT" = 0 ]; then
		make_keys
		private_key=$KEYS_DIR/server.key
		authorized=$KEYS_DIR/authorized
	fi
	if [ "${RECEIVER:-upstream}" = quic ]; then
		make_quic_keys
		private_key=$QUIC_KEYS_DIR/server.key
		authorized=$QUIC_KEYS_DIR/authorized
	fi
	QUIC_PRIVATE_KEY="$private_key" QUIC_AUTHORIZED_KEYS="$authorized" \
		FREEWHEEL_RECORDING_DIR="$copies" FREEWHEEL_PLAINTEXT="$FREEWHEEL_PLAINTEXT" \
		FREEWHEEL_PRIVATE_KEY="$private_key" FREEWHEEL_AUTHORIZED_KEYS="$authorized" \
		FREEWHEEL_CIPHER="$FREEWHEEL_CIPHER" FREEWHEEL_REPLAY_WINDOW_PACKETS="$FREEWHEEL_REPLAY_WINDOW_PACKETS" \
		in_server "$RECEIVER_PROGRAM" "$SRTLA_PORT" 127.0.0.1 "$SRT_LISTENER_PORT" 2>> "$OUT/$SCENARIO.receiver.log" &
	sleep 0.3
	mark "receiver started"
}

stop_receiver() {
	in_server pkill -f "$RECEIVER_PROGRAM" || true
	mark "receiver stopped"
}

# write_sender_ips <sender> <k…>: the links a sender uses (reread on SIGHUP).
write_sender_ips() {
	local sender=$1
	shift
	: > "/tmp/srtla_ips.$sender"
	for k in "$@"; do link_ip "$k" >> "/tmp/srtla_ips.$sender"; done
}

# start_sender <sender> <k…>: the sender on the given links; its exit is marked. With the
# adaptive encoder, freewheel-sender also probes the links' spare capacity up to what the
# encoder's ceiling ($BITRATE) needs.
start_sender() {
	local sender=$1
	shift
	write_sender_ips "$sender" "$@"
	local max_video_bps="" audio_bps="" recording="" private_key="" server_key=""
	if recording_on; then recording=$(recording_path "$sender"); fi
	if [ "${SENDER:-upstream}" = transport ] && [ "$FREEWHEEL_PLAINTEXT" = 0 ]; then
		make_keys
		private_key=$KEYS_DIR/box.$sender.key
		server_key=$KEYS_DIR/server.key.pub
	fi
	if [ "${SENDER:-upstream}" = quic ]; then
		make_quic_keys
		private_key=$QUIC_KEYS_DIR/box.$sender.key
		server_key=$QUIC_KEYS_DIR/server.key.pub
		ip -n box route replace default via "10.$1.0.1" dev "m$1"
	fi
	if [ "$ENCODER" = adaptive ]; then
		max_video_bps=$(bitrate_bps "$BITRATE")
		audio_bps=$AUDIO_BPS
	fi
	(
		status=0
		QUIC_PRIVATE_KEY="$private_key" QUIC_SERVER_PUBLIC_KEY="$server_key" \
			FREEWHEEL_CAPACITY_SOCKET="$CAPACITY_SOCKET_PREFIX.$sender.sock" \
			FREEWHEEL_MAX_VIDEO_BPS="$max_video_bps" FREEWHEEL_AUDIO_BPS="$audio_bps" \
			FREEWHEEL_RECORDING="$recording" FREEWHEEL_PLAINTEXT="$FREEWHEEL_PLAINTEXT" \
			FREEWHEEL_PRIVATE_KEY="$private_key" FREEWHEEL_SERVER_PUBLIC_KEY="$server_key" \
			FREEWHEEL_CIPHER="$FREEWHEEL_CIPHER" \
			in_box "$SENDER_PROGRAM" "$((6000 + sender))" "$RECEIVER_IP" "$SRTLA_PORT" "/tmp/srtla_ips.$sender" \
			>> "$OUT/$SCENARIO.sender.$sender.log" 2>&1 || status=$?
		mark "sender $sender exited with $status"
	) &
	sleep 0.3
	mark "sender $sender started on links $*"
}

stop_sender() {
	in_box pkill -f "$SENDER_NAME $((6000 + $1))" || true
	mark "sender $1 stopped"
}

# reload_sender_links <sender> <k…>: rewrite the link list and send SIGHUP, as belaUI does.
reload_sender_links() {
	local sender=$1
	shift
	write_sender_ips "$sender" "$@"
	in_box pkill -HUP -f "$SENDER_NAME $((6000 + sender))"
	mark "sender $sender reloaded with links $*"
}

# start_stream <sender> <seconds> [now]: test pattern → SRT caller → sender. The encoder starts
# once the SRT caller is connected, so the run does not depend on how fast the handshake was:
# bytes sent before that are dropped, and with them the first keyframe and its whole GOP. `now`
# starts it at once, for scenarios about video lost before the connection (cold-start).
# The encoder also keeps what it sent in <scenario>.sent.<sender>.ts, to check the received
# video frame by frame.
start_stream() {
	local sender=$1 seconds=$2 when=${3:-connected}
	local caller_log="$OUT/$SCENARIO.srt-caller.$sender.log"
	local connections
	connections=$(srt_connections "$caller_log")
	in_box srt-live-transmit "udp://127.0.0.1:$((7000 + sender))" \
		"srt://127.0.0.1:$((6000 + sender))?latency=$SRT_LATENCY_MS" \
		>> "$caller_log" 2>&1 &
	if [ "$when" = connected ]; then
		wait_for_srt_connection "$caller_log" "$connections" "$sender"
	fi
	local outputs="[f=mpegts]udp://127.0.0.1:$((7000 + sender))?pkt_size=1316|[f=mpegts]$OUT/$SCENARIO.sent.$sender.ts"
	if [ "$ENCODER" = adaptive ]; then
		# Raw frames → lab-encoder (its bitrate marks go to the marks file) → ffmpeg puts it in
		# MPEG-TS with the audio, made live by its own ffmpeg into a FIFO. Both inputs are read
		# by the wall clock (a raw H.264 pipe has no timestamps: otherwise the muxer holds the
		# video back ~25 s), then setts numbers their packets at their own rate (two frames read
		# in the same millisecond would share a timestamp, which MPEG-TS refuses). Audio made by
		# the muxer itself instead runs on another clock, and the muxer then sends the video in
		# bursts with 100–250 ms holes, ~3 a second, which SRT turns into late frames.
		local audio_fifo="$AUDIO_FIFO_PREFIX.$sender.aac"
		rm -f "$audio_fifo"
		mkfifo "$audio_fifo"
		ffmpeg -loglevel error -re -f lavfi -i sine=frequency=440 -t "$seconds" \
			-c:a aac -b:a "$AUDIO_BPS" -f adts -y "$audio_fifo" 2>> "$OUT/$SCENARIO.ffmpeg.log" &
		in_box sh -c "ffmpeg -loglevel error -re -f lavfi -i testsrc2=size=1280x720:rate=30 -t $seconds -f rawvideo -pix_fmt yuv420p - \
			| $LAB_ENCODER --width 1280 --height 720 --fps 30 --keyint 60 --max-bitrate $(bitrate_bps "$BITRATE") \
				--audio-bitrate $AUDIO_BPS --capacity-socket $CAPACITY_SOCKET_PREFIX.$sender.sock 2>> $OUT/$SCENARIO.marks \
			| ffmpeg -loglevel error -probesize 100000 -analyzeduration 0 -f h264 -framerate 30 -use_wallclock_as_timestamps 1 -i - \
				-probesize 32 -analyzeduration 0 -use_wallclock_as_timestamps 1 -f aac -i $audio_fifo \
				-map 0:v -map 1:a -c copy -bsf:v 'setts=ts=N/(30*TB)' -bsf:a 'setts=ts=N*1024/(44100*TB)' -t $seconds \
				-f tee '$outputs'" \
			2>> "$OUT/$SCENARIO.ffmpeg.log" &
	else
		in_box ffmpeg -loglevel error -re -f lavfi -i "testsrc2=size=1280x720:rate=30" \
			-f lavfi -i "sine=frequency=440" -t "$seconds" \
			-c:v libx264 -preset ultrafast -tune zerolatency \
			-b:v "$BITRATE" -maxrate "$BITRATE" -bufsize "$BITRATE" -g 60 \
			-c:a aac -b:a 128k -map 0:v -map 1:a -f tee "$outputs" \
			2>> "$OUT/$SCENARIO.ffmpeg.log" &
	fi
	mark "stream $sender started at $BITRATE for ${seconds}s"
	mark "stream $sender encoder $ENCODER"
	if recording_on; then start_recording "$sender" "$seconds"; fi
}

# bitrate_bps <rate>: 3M, 800k or 2500000 → bit/s.
bitrate_bps() {
	case "$1" in
		*M) echo $((${1%M} * 1000000)) ;;
		*k) echo $((${1%k} * 1000)) ;;
		*) echo "$1" ;;
	esac
}

readonly SRT_CONNECTED="SRT target connected"
readonly SRT_CONNECT_TIMEOUT_TENTHS=100

# srt_connections <log>: how many times an SRT caller logged a connection.
srt_connections() {
	local count
	count=$(grep -c "$SRT_CONNECTED" "$1" 2> /dev/null || true)
	echo "${count:-0}"
}

# wait_for_srt_connection <log> <connections before> <sender>: up to 10 s for one more.
wait_for_srt_connection() {
	local log=$1 before=${2:-0} sender=$3 tenths=0
	while [ "$(srt_connections "$log")" -le "$before" ]; do
		if [ "$tenths" -ge "$SRT_CONNECT_TIMEOUT_TENTHS" ]; then
			mark "SRT caller $sender not connected after 10 s, encoder started anyway"
			return
		fi
		sleep 0.1
		tenths=$((tenths + 1))
	done
	mark "SRT caller $sender connected"
}

# start_raw_stream <sender> <seconds> <bits per second>: random bytes at a fixed rate through SRT,
# for throughput: no encoder to pace or to load the CPU. SRT payloads of 1316 bytes, like MPEG-TS.
start_raw_stream() {
	local sender=$1 seconds=$2 rate=$3
	local caller_log="$OUT/$SCENARIO.srt-caller.$sender.log"
	local connections
	connections=$(srt_connections "$caller_log")
	# The caller appends to its log while the subshell waits for it to say it connected.
	# shellcheck disable=SC2094
	(
		# Marks go to stderr here: stdout is the stream.
		wait_for_srt_connection "$caller_log" "$connections" "$sender" >&2
		head -c "$((rate * seconds / 8))" /dev/urandom | pv -q -L "$((rate / 8))" -B 65536
	) | in_box srt-live-transmit -chunk:1316 file://con \
		"srt://127.0.0.1:$((6000 + sender))?latency=$SRT_LATENCY_MS&maxbw=0" \
		>> "$caller_log" 2>&1 &
	mark "raw stream $sender started at $rate bit/s for ${seconds}s"
}

# start_all <seconds> <k…>: SRT listener, receiver, sender 1 on the given links, stream.
start_all() {
	local seconds=$1
	shift
	start_srt_listener
	start_receiver
	start_sender 1 "$@"
	start_stream 1 "$seconds"
}

stop_all() {
	sample_resources
	in_box pkill -f ffmpeg || true
	sleep 1
	in_box pkill -f "$SENDER_PROGRAM" || true
	in_box pkill -f srt-live-transmit || true
	in_server pkill -f "$RECEIVER_PROGRAM" || true
	in_server pkill -f srt-live-transmit || true
}

# sample_memory: marks the resident memory of the sender and the receiver, in kB.
sample_memory() {
	mark "memory sender $(resident_kb "$SENDER_PROGRAM")"
	mark "memory receiver $(resident_kb "$RECEIVER_PROGRAM")"
}

# sample_resources: CPU time and peak resident memory of the sender and the receiver, since they
# started, marked as "resources <role> cpu_ms=<n> peak_kb=<n>" (summed over their processes).
sample_resources() {
	mark "resources sender $(process_resources "$SENDER_PROGRAM")"
	mark "resources receiver $(process_resources "$RECEIVER_PROGRAM")"
}

# process_resources <binary>: "cpu_ms=<user + system> peak_kb=<VmHWM>" of the processes running it.
process_resources() {
	local ticks=0 peak_kb=0 pid stat hwm
	local hertz
	hertz=$(getconf CLK_TCK)
	for pid in $(pgrep -f "^$1( |$)" || true); do
		stat=$(cut -d')' -f2- "/proc/$pid/stat" 2> /dev/null) || continue
		# After "pid (comm)": field 12 is utime, 13 stime (14 and 15 of the whole line).
		ticks=$((ticks + $(echo "$stat" | awk '{ print $12 + $13 }')))
		hwm=$(awk '/^VmHWM:/ { print $2 }' "/proc/$pid/status" 2> /dev/null || echo 0)
		peak_kb=$((peak_kb + ${hwm:-0}))
	done
	echo "cpu_ms=$((ticks * 1000 / hertz)) peak_kb=$peak_kb"
}

# resident_kb <binary>: total resident memory of the processes running it, in kB.
resident_kb() {
	local pids
	pids=$(pgrep -d, -f "$1" || true)
	if [ -z "$pids" ]; then
		echo 0
		return
	fi
	ps -o rss= -p "$pids" | awk '{ total += $1 } END { print total + 0 }'
}

# write_frame_digests: one MD5 per encoded video frame, keyed by its timestamp, of what each
# stream sent and of what the SRT listener received. Hashing the compressed frames, not the
# decoded pictures, tells intact frames from damaged ones exactly. -copyts keeps the stream's own
# timestamps: otherwise each file is shifted to its own start and a late first packet offsets them all.
write_frame_digests() {
	local sent
	for sent in "$OUT/$SCENARIO".sent.*.ts; do
		[ -f "$sent" ] || continue
		frame_digests "$sent" > "${sent%.ts}.frames"
	done
	: > "$OUT/$SCENARIO.received.frames"
	if [ -s "$OUT/$SCENARIO.ts" ]; then
		frame_digests "$OUT/$SCENARIO.ts" > "$OUT/$SCENARIO.received.frames"
	fi
}

# write_frame_times: when each frame of stream <s> left the encoder (<scenario>.sent.<s>.times),
# from the capture of its UDP output, which is then deleted (it holds the whole video).
# The delivery side is written live by the listener (<scenario>.received.times).
write_frame_times() {
	local sent sender
	if [ -x "$FRAME_TIMES" ] && [ -f "$OUT/$SCENARIO.stream.pcap" ]; then
		for sent in "$OUT/$SCENARIO".sent.*.ts; do
			[ -f "$sent" ] || continue
			sender=${sent%.ts}
			sender=${sender##*.}
			"$FRAME_TIMES" pcap "$OUT/$SCENARIO.stream.pcap" "$((STREAM_PORT_BASE + sender))" > "${sent%.ts}.times" || true
		done
	fi
	rm -f "$OUT/$SCENARIO.stream.pcap"
}

frame_digests() {
	ffmpeg -loglevel quiet -err_detect ignore_err -copyts -i "$1" -map 0:v -c copy -f framemd5 - || true
}
