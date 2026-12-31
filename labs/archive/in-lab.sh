#!/usr/bin/env bash
# One scenario of run.sh, inside the lab's container: in-lab.sh <scenario>
#
#   /box ─ freewheel-sender ─▶ freewheel-receiver ─ /server ─ freewheel-archiver ─SSH, port 23─▶ sshd ─ /storage
#          └ status ─ freewheel-agent ─HTTP─▶ freewheel-server ─ real names ─┘
#
# Each program is started again when it ends, as systemd does.
set -euo pipefail

readonly BIN=/opt/freewheel APPS=/opt/freewheel-apps OUT=/out
readonly BOX=/box SERVER=/server STORAGE=/storage/recordings/plaintext RUN=/run/lab
readonly COPIES="$SERVER/plaintext"
readonly STATUS="$RUN/upload-status.json"
readonly RECEIVER_PORT=5000 SENDER_PORT=6000 SRT_PORT=5002
readonly RECORDING_BYTES=3000000
readonly STARTED_AGAIN_AFTER_S=0.3
readonly PATIENCE_S=90

# Read by the programs. Times are short: what days do to a recording is in crates/recording-archive/tests.
export FREEWHEEL_PLAINTEXT=1
export FREEWHEEL_RECORDING_DIR="$SERVER" FREEWHEEL_RECORDING_RESERVE_MB=10
export FREEWHEEL_RECORDINGS_DIR="$BOX" FREEWHEEL_UPLOAD_STATUS="$STATUS"
export FREEWHEEL_ARCHIVE_HOST=127.0.0.1 FREEWHEEL_ARCHIVE_USER=storage FREEWHEEL_ARCHIVE_KEY="$RUN/archive.key"
export FREEWHEEL_ARCHIVE_KNOWN_HOSTS="$RUN/known_hosts" FREEWHEEL_ARCHIVE_NAMES_DIR="$RUN/boxes"
export FREEWHEEL_SERVER_ADDRESS=127.0.0.1 FREEWHEEL_SERVER_DIR="$RUN/telemetry" FREEWHEEL_BOXES="$RUN/box-addresses"
export FREEWHEEL_SERVER_URL=http://127.0.0.1:7000 FREEWHEEL_AGENT_DIR="$RUN/agent" FREEWHEEL_AGENT_SOCKET="$RUN/agent.sock"
export FREEWHEEL_STATUS_PERIOD_S=0.5
export FREEWHEEL_ARCHIVE_KEEP_LOCAL_S=5 FREEWHEEL_ARCHIVE_SETTLE_S=1 FREEWHEEL_ARCHIVE_PERIOD_S=1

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

# within <seconds> <command...>: it succeeds before that.
within() {
	local deadline=$((SECONDS + $1))
	shift
	until "$@"; do
		[ "$SECONDS" -lt "$deadline" ] || return 1
		sleep 0.2
	done
}

# keep_running <name> <command...>: started again each time it ends.
keep_running() {
	local name=$1
	shift
	while true; do
		"$@" >> "$OUT/$name.log" 2>&1 || true
		sleep "$STARTED_AGAIN_AFTER_S"
	done 2> /dev/null # each kill would be told
}

storage_up() { /usr/sbin/sshd -f /etc/ssh/storage_box_config; }

# Its connections die with it.
storage_down() {
	pkill -KILL sshd || true
	while pgrep sshd > /dev/null; do sleep 0.05; done
}

prepare() {
	mkdir -p "$BOX" "$RUN/boxes"
	ssh-keygen -q -t ed25519 -N '' -f /run/sshd/host_key
	ssh-keygen -q -t ed25519 -N '' -f "$FREEWHEEL_ARCHIVE_KEY"
	cp "$FREEWHEEL_ARCHIVE_KEY.pub" /run/sshd/authorized_keys
	chmod 644 /run/sshd/authorized_keys
	echo "[127.0.0.1]:23 $(cut -d' ' -f1,2 /run/sshd/host_key.pub)" > "$FREEWHEEL_ARCHIVE_KNOWN_HOSTS"
	echo 127.0.0.1 > "$RUN/links"
	echo "127.0.0.1 plaintext" > "$FREEWHEEL_BOXES"
	storage_up
}

start_receiver() { keep_running receiver "$BIN/freewheel-receiver" "$RECEIVER_PORT" 127.0.0.1 "$SRT_PORT" & }
start_sender() { keep_running sender "$BIN/freewheel-sender" "$SENDER_PORT" 127.0.0.1 "$RECEIVER_PORT" "$RUN/links" & }
start_archiver() { keep_running archiver "$BIN/freewheel-archiver" & }
start_agent() { keep_running agent "$APPS/freewheel-agent" & }
start_server() { keep_running server "$APPS/freewheel-server" & }

start_all() {
	start_receiver
	start_sender
	start_archiver
	start_agent
	start_server
}

# record <name> [bytes]: one more recording on the box, finished.
record() {
	head -c "${2:-$RECORDING_BYTES}" /dev/urandom > "$BOX/.$1"
	mv "$BOX/.$1" "$BOX/$1"
}

digest() { sha256sum "$1" | cut -d' ' -f1; }

# said_safe: the id and the name of each recording the box was told is safe.
said_safe() {
	[ ! -e "$STATUS" ] || tr '{' '\n' < "$STATUS" | sed -n 's/^"id":"\([0-9a-f]*\)","name":"\([^"]*\)".*"safe":true.*/\1 \2/p'
}

all_safe() { [ "$(said_safe | wc -l)" = "$(find "$BOX" -maxdepth 1 -type f ! -name '.*' | wc -l)" ]; }
on_server() { find "$COPIES" -name '*.recording' | wc -l; }
none_on_server() { [ "$(on_server)" = 0 ] && all_safe; }
archived() { [ "$(find "$COPIES" -name '*.archived' 2> /dev/null | wc -l)" -ge "$1" ]; }

# stored_as <id> <name>: the recording's first name on the storage.
stored_as() { echo "${2%.*}.${1:0:8}.${2##*.}"; }

# lost: the recordings said safe that are whole neither on the server nor on the storage.
lost() {
	local id name expected file found
	while read -r id name; do
		expected=$(digest "$BOX/$name")
		found=no
		# The server's first: a copy that leaves meanwhile is on the storage by then.
		for file in "$COPIES/$id.recording" "$STORAGE/${name%.*}.${id:0:8}"*; do
			case "$file" in *.partial) continue ;; esac
			if [ -e "$file" ] && [ "$(digest "$file" 2> /dev/null)" = "$expected" ]; then found=yes; fi
		done
		if [ "$found" = no ]; then echo "$name"; fi
	done < <(said_safe)
}

# under_real_names: every recording of the box is on the storage, under its own name.
under_real_names() {
	local id name count=0
	while read -r id name; do
		[ "$(digest "$STORAGE/$(stored_as "$id" "$name")" 2> /dev/null)" = "$(digest "$BOX/$name")" ] || return 1
		count=$((count + 1))
	done < <(said_safe)
	[ "$count" -gt 0 ]
}

# All of it archived and gone from the server, and nothing sent again by a box that starts again.
ends_well() {
	local chunks
	check "every recording left the server" within "$PATIENCE_S" none_on_server
	check "each one is on the storage under its real name" under_real_names
	check "none is lost" same "$(lost)" ""
	chunks=$(grep -c 'goes up' "$OUT/sender.log")
	pkill -KILL freewheel-send
	check "the box starts again and asks for each" within "$PATIENCE_S" asked_again "$chunks"
	check "it is told all is safe" within "$PATIENCE_S" all_safe
	sleep 2
	check "it sent nothing: the server has no copy again" same "$(find "$COPIES" -name '*.partial' -o -name '*.recording' | wc -l)" 0
}

asked_again() { # <recordings asked before>
	[ "$(grep -c 'goes up' "$OUT/sender.log")" -ge $(($1 + $(find "$BOX" -maxdepth 1 -type f ! -name '.*' | wc -l))) ]
}

scenario_every_day() {
	record ride-1.ts
	record ride-2.ts
	record empty.ts 0
	start_all
	check "the storage has them all" within "$PATIENCE_S" archived 3
	check "the server still has them" same "$(on_server)" 3
	ends_well
	check "each was sent there once" same "$(grep -c 'bytes, checked' "$OUT/archiver.log")" 3
}

scenario_storage_down() {
	storage_down
	record ride-1.ts
	record ride-2.ts
	start_all
	check "all safe on the server" within "$PATIENCE_S" all_safe
	sleep 12
	check "the server keeps them, long after they could leave" same "$(on_server)" 2
	check "it is said once" same "$(grep -c 'tried again later' "$OUT/archiver.log")" 1
	storage_up
	check "the storage has them once back" within "$PATIENCE_S" archived 2
	storage_down
	sleep 8
	check "down when they could leave: they stay" same "$(on_server)" 2
	storage_up
	ends_well
}

scenario_another_storage() {
	# Something else answers at the storage's address: nothing must go there.
	storage_down
	rm /run/sshd/host_key*
	ssh-keygen -q -t ed25519 -N '' -f /run/sshd/host_key
	storage_up
	record ride-1.ts
	start_all
	check "all safe on the server" within "$PATIENCE_S" all_safe
	sleep 8
	check "the server keeps it" same "$(on_server)" 1
	check "the other machine got nothing" same "$(find /storage -name 'ride*' | wc -l)" 0
	check "it is said" grep -q "Host key verification failed" "$OUT/archiver.log"
}

scenario_damaged_there() {
	local file
	record ride-1.ts
	start_all
	check "the storage has it" within "$PATIENCE_S" archived 1
	file=$(find "$STORAGE" -name 'ride-1.*.ts')
	printf 'rotten' | dd of="$file" bs=1 seek=1000 conv=notrunc status=none
	check "the storage's copy is found damaged" within "$PATIENCE_S" grep -q "damaged or gone" "$OUT/archiver.log"
	check "the server still has it" same "$(on_server)" 1
	check "none is lost" same "$(lost)" ""
	check "then it leaves" within "$PATIENCE_S" none_on_server
	check "the storage has it, beside the damaged one" same "$(digest "${file%.ts}-2.ts")" "$(digest "$BOX/ride-1.ts")"
	check "which is still there" test -e "$file"
}

scenario_disk_full() {
	# 64 MB, 10 of them for the rest of the server.
	local number
	storage_down
	for number in 1 2 3 4 5 6 7; do record "ride-$number.ts" 10000000; done
	start_all
	check "the box is told the disk is full" within "$PATIENCE_S" grep -qs '"upload":"server_disk_full"' "$STATUS"
	check "$(df --output=avail -B1 "$SERVER" | tail -1) bytes are left to the rest of the server" \
		test "$(df --output=avail -B1 "$SERVER" | tail -1)" -ge 9900000
	storage_up
	ends_well
}

scenario_killed() {
	local number kill
	RANDOM=$KILLS_SEED
	echo "KILLS_SEED=$KILLS_SEED"
	start_all
	for number in $(seq 1 60); do
		if [ $((number % 5)) = 1 ]; then record "ride-$number.ts"; fi
		sleep "0.$((RANDOM % 10))"
		kill=$((RANDOM % 7))
		case "$kill" in
			0) pkill -KILL freewheel-recei || true ;;
			1) pkill -KILL freewheel-send || true ;;
			2 | 3) pkill -KILL freewheel-archi || true ;;
			4) storage_down && storage_up ;;
			5) pkill -KILL freewheel-agent || true ;;
			6) pkill -KILL freewheel-serve || true ;;
		esac
		if [ $((number % 4)) = 0 ]; then
			lost >> "$OUT/lost"
		fi
	done
	check "none was ever lost" same "$(cat "$OUT/lost")" ""
	ends_well
}

prepare
"scenario_${1//-/_}"
find /storage "$SERVER" -type f -exec ls -l {} + > "$OUT/files"
if [ "$FAILURES" != 0 ]; then
	tail -n 30 "$OUT"/*.log
	exit 1
fi
