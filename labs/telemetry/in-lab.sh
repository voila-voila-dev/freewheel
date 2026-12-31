#!/usr/bin/env bash
# One scenario of run.sh, inside the lab's container: in-lab.sh <scenario>
#
#   feeder ─ Unix socket ─▶ freewheel-agent ─ /box ─ 10.9.0.2 ══ HTTP ══▶ 10.9.0.1 ─ freewheel-server ─ /server
#                           (namespace `box`)                             (namespace `server`)
#
# The feeder stands for the box's programs: it numbers its points from 1 (`at_ms`), and gives a batch again until it is told
# that it is kept. Each program is started again when it ends, as systemd does.
set -euo pipefail

readonly BIN=/opt/freewheel OUT=/out RUN=/run/lab
readonly DATABASE=/server/telemetry.sqlite
readonly SERVER_ADDRESS=10.9.0.1 BOX_ADDRESS=10.9.0.2 STRANGER_ADDRESS=10.9.0.3
readonly STARTED_AGAIN_AFTER_S=0.3
readonly PATIENCE_S=90

# Read by the programs. Periods are short: more happens in a minute.
export FREEWHEEL_SERVER_ADDRESS="$SERVER_ADDRESS" FREEWHEEL_SERVER_DIR=/server FREEWHEEL_BOXES="$RUN/boxes"
export FREEWHEEL_ARCHIVE_NAMES_DIR="$RUN/names"
export FREEWHEEL_SERVER_URL="http://$SERVER_ADDRESS:7000" FREEWHEEL_AGENT_DIR=/box/agent
export FREEWHEEL_AGENT_SOCKET="$RUN/agent.sock" FREEWHEEL_UPLOAD_STATUS="$RUN/upload-status.json"
export FREEWHEEL_POINTS_PERIOD_S=0.2 FREEWHEEL_STATUS_PERIOD_S=0.5

FAILURES=0
GIVEN=0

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

prepare() {
	mkdir -p "$RUN"
	echo "$BOX_ADDRESS plaintext" > "$FREEWHEEL_BOXES"
	ip netns add box
	ip netns add server
	ip link add to-server netns box type veth peer name to-box netns server
	ip -n box addr add "$BOX_ADDRESS/24" dev to-server
	ip -n box addr add "$STRANGER_ADDRESS/24" dev to-server
	ip -n server addr add "$SERVER_ADDRESS/24" dev to-box
	local namespace
	for namespace in box server; do ip -n "$namespace" link set lo up; done
	ip -n box link set to-server up
	ip -n server link set to-box up
	network "delay 30ms"
}

# network <netem…>: what happens to each packet, both ways.
network() {
	# shellcheck disable=SC2086 # several words
	tc -n box qdisc replace dev to-server root netem $1
	# shellcheck disable=SC2086
	tc -n server qdisc replace dev to-box root netem $1
}

start_server() { keep_running server ip netns exec server "$BIN/freewheel-server" & }
start_agent() {
	keep_running agent ip netns exec box "$BIN/freewheel-agent" &
	AGENT_LOOP=$!
}
start_all() {
	start_server
	start_agent
}
stop_agent() {
	kill "$AGENT_LOOP"
	pkill -KILL freewheel-agent || true
}

# points <first> <last>: a batch of the feeder, as JSON.
points() {
	jq -nc --argjson first "$1" --argjson last "$2" \
		'{points: [range($first; $last + 1) | {atMs: ., kind: "position", data: {latitude: 47.9, longitude: (-1.6 + . / 1e6), altitude: null}}]}'
}

# give_once <id> <body>: prints the agent's answer.
give_once() {
	curl --silent --max-time 5 --output /dev/null --write-out '%{http_code}' --unix-socket "$FREEWHEEL_AGENT_SOCKET" \
		--request PUT --header 'content-type: application/json' --data-binary "@$2" "http://agent/telemetry/batches/$1" || true
}

# give <count>: the next points, until the agent has them.
give() {
	local first=$((GIVEN + 1)) last=$((GIVEN + $1)) answer
	points "$first" "$last" > "$RUN/batch"
	until answer=$(give_once "points-$first-$last" "$RUN/batch") && [ "$answer" = 204 ]; do
		echo "$answer" >> "$OUT/feeder.log"
		sleep 0.1
	done
	GIVEN=$last
}

on_server() { sqlite3 -readonly "$DATABASE" ".timeout 5000" "$1" 2> /dev/null || echo "none"; }
distinct_points() { on_server "SELECT count(DISTINCT at_ms) FROM points"; }
all_there() { [ "$(distinct_points)" = "$GIVEN" ]; }

ends_well() {
	check "all $GIVEN points are on the server" within "$PATIENCE_S" all_there
	check "each once, from the first to the last" \
		same "$(on_server "SELECT count(*), min(at_ms), max(at_ms) FROM points")" "$GIVEN|1|$GIVEN"
	check "each as it was measured" same "$(on_server "SELECT count(*) FROM points
		WHERE kind = 'position' AND data ->> 'latitude' = 47.9 AND abs(data ->> 'longitude' - (-1.6 + at_ms / 1e6)) < 1e-9")" "$GIVEN"
	check "the box keeps none of them" within "$PATIENCE_S" box_is_empty
}

box_is_empty() {
	[ "$(sqlite3 -readonly "$FREEWHEEL_AGENT_DIR/outbox.sqlite" ".timeout 5000" "SELECT count(*) FROM points" 2> /dev/null)" = 0 ]
}

# The sender of the recordings, which writes its status every second.
start_sender() {
	while true; do
		cp /opt/upload-status.json "$FREEWHEEL_UPLOAD_STATUS.next"
		mv "$FREEWHEEL_UPLOAD_STATUS.next" "$FREEWHEEL_UPLOAD_STATUS"
		sleep 1
	done &
	SENDER=$!
}

says() { "$BIN/freewheel-server" status 2> /dev/null | tee "$OUT/status" | grep -q "$1"; }

scenario_every_day() {
	local answer
	start_sender
	start_all
	for _ in $(seq 1 20); do give 5; done
	ends_well
	check "the archiver has the recordings' names" within 10 cmp <(jq -S . /opt/upload-status.json) <(jq -S . "$RUN/names/plaintext.json")
	check "the server says where the recordings stand" within 10 says "1 of 3 safe, 12 GB left"
	check "and that the box is there" says "last news [0-3] s ago"
	kill "$SENDER"
	check "it says when the box's sender stops" within 15 says "the box's sender is not running"
	answer=$(ip netns exec box curl --silent --output /dev/null --write-out '%{http_code}' --interface "$STRANGER_ADDRESS" \
		--request PUT --data '{"upload":null}' "$FREEWHEEL_SERVER_URL/telemetry/status")
	check "another machine of the tunnel is refused" same "$answer" 403
	check "what they keep is for their own user and group" \
		same "$(find /server /box "$RUN/names" -type f -perm /007 | wc -l)" 0
	check "no position in the logs" same "$(cat "$OUT"/*.log | grep -c '47\.9')" 0
}

scenario_three_hours_offline() {
	local started
	network "loss 100%"
	start_all
	# A point a second.
	for _ in $(seq 1 12); do give 900; done
	sleep 12
	check "the server has nothing yet" same "$(distinct_points)" 0
	check "hours without a network are a few lines in the log" test "$(wc -l < "$OUT/agent.log")" -le 5
	network "delay 100ms loss 5% rate 500kbit"
	started=$SECONDS
	check "all are there within two minutes of a poor network" within 120 all_there
	echo "      $((SECONDS - started)) s for $GIVEN points"
	ends_well
}

scenario_cuts() {
	RANDOM=$KILLS_SEED
	echo "KILLS_SEED=$KILLS_SEED"
	start_all
	for _ in $(seq 1 60); do
		give $((RANDOM % 40 + 1))
		case $((RANDOM % 4)) in
			0) network "loss 100%" ;;
			1) network "delay 80ms loss 30%" ;;
			*) network "delay 30ms" ;;
		esac
		sleep "0.$((RANDOM % 10))"
	done
	network "delay 30ms"
	ends_well
}

scenario_killed() {
	RANDOM=$KILLS_SEED
	echo "KILLS_SEED=$KILLS_SEED"
	start_all
	for _ in $(seq 1 120); do
		give $((RANDOM % 400 + 1))
		case $((RANDOM % 6)) in
			0 | 1) pkill -KILL freewheel-agent || true ;;
			2 | 3) pkill -KILL freewheel-serve || true ;;
			4) network "loss 100%" ;;
			5) network "delay $((RANDOM % 40))ms" ;;
		esac
		sleep "0.$((RANDOM % 6))"
	done
	network "delay 30ms"
	ends_well
}

scenario_server_disk_full() {
	start_all
	give 100
	check "the first ones are there" within "$PATIENCE_S" all_there
	dd if=/dev/zero of=/server/filler bs=64k status=none 2> /dev/null || true
	for _ in $(seq 1 10); do give 1000; done
	check "the server says it cannot keep them" within 20 grep -q "cannot keep what a box sent" "$OUT/server.log"
	check "the box keeps them" test "$(distinct_points)" -lt "$GIVEN"
	rm /server/filler
	ends_well
}

scenario_box_disk_full() {
	network "loss 100%"
	start_all
	give 100
	dd if=/dev/zero of=/box/filler bs=64k status=none 2> /dev/null || true
	(sleep 6 && rm /box/filler) &
	for _ in $(seq 1 10); do give 1000; done
	check "a program was told its points were not kept" grep -q 503 "$OUT/feeder.log"
	network "delay 30ms"
	ends_well
}

scenario_box_disk_replaced() {
	start_all
	give 50
	check "the first ones are there" within "$PATIENCE_S" all_there
	stop_agent
	rm -r "$FREEWHEEL_AGENT_DIR"
	start_agent
	give 50
	ends_well
}

scenario_box_back_in_time() {
	# The box's disk is put back as it was: it gives again numbers the server has.
	start_all
	give 50
	check "the first ones are there" within "$PATIENCE_S" all_there
	check "the box keeps none" within "$PATIENCE_S" box_is_empty
	stop_agent
	cp -r "$FREEWHEEL_AGENT_DIR" "$RUN/backup"
	start_agent
	give 50
	check "more are there" within "$PATIENCE_S" all_there
	stop_agent
	rm -r "$FREEWHEEL_AGENT_DIR"
	cp -r "$RUN/backup" "$FREEWHEEL_AGENT_DIR"
	start_agent
	give 50
	ends_well
	check "it is said" grep -q "sent again under a new name" "$OUT/agent.log"
}

prepare
"scenario_${1//-/_}"
if [ "$FAILURES" != 0 ]; then
	tail -n 30 "$OUT"/*.log
	exit 1
fi
