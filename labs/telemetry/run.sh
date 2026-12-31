#!/usr/bin/env bash
# The telemetry, with the real programs (docs/technical/plans/m2.md, step 8): points are given to the box's agent, which
# sends them to the server through a network that is cut, slow or lossy, while both are killed, their disks fill up, or the
# box's is replaced. Every point the agent took must reach the server's disk, once.
#   run.sh [scenario…]      every scenario of in-lab.sh by default
#   KILLS_SEED=<n> draws the cuts and the kills again.
# Needs Docker and Bun. Everything stays in .cache/telemetry/. Nothing leaves this machine.
set -euo pipefail

lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
out="$root/.cache/telemetry"
scenarios=("$@")
if [ ${#scenarios[@]} -eq 0 ]; then
	while read -r scenario; do scenarios+=("$scenario"); done < <(sed -n 's/^scenario_\([a-z_]*\)() .*/\1/p' "$lab/in-lab.sh" | tr _ -)
fi

# Created here, as the user: the containers run as root and would own them.
mkdir -p "$out"
"$lab/../build-apps.sh"
docker build -q -t freewheel-telemetry-lab "$lab" > /dev/null

failed=0
for scenario in "${scenarios[@]}"; do
	echo "== $scenario"
	rm -rf "${out:?}/$scenario"
	mkdir -p "$out/$scenario"
	# Both disks are small and in memory: they can be filled.
	docker run --rm --privileged --tmpfs /box:size=32m --tmpfs /server:size=32m -e KILLS_SEED="${KILLS_SEED:-$RANDOM}" \
		-v "$root/.cache/lab-apps:/opt/freewheel:ro" -v "$lab/in-lab.sh:/opt/in-lab.sh:ro" \
		-v "$root/packages/domain/fixtures/upload-status.json:/opt/upload-status.json:ro" \
		-v "$out/$scenario:/out" freewheel-telemetry-lab /opt/in-lab.sh "$scenario" || failed=$((failed + 1))
done
echo
if [ "$failed" != 0 ]; then
	echo "$failed scenarios failed."
	exit 1
fi
echo "All good."
