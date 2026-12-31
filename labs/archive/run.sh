#!/usr/bin/env bash
# The recordings' second copy, with the real programs (docs/technical/plans/m2.md, step 7): a box's folder goes up to
# the server, the archiver copies it over SSH to a storage box, and the server's copies leave. Meanwhile the storage goes
# down, damages what it holds, and everything is killed again and again: a recording the box was told is safe must always be
# whole on the server or on the storage.
#   run.sh [scenario…]      every scenario of in-lab.sh by default
#   KILLS_SEED=<n> draws the kills again.
# Needs Docker and Bun. Everything stays in .cache/archive/. Nothing leaves this machine.
set -euo pipefail

lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
out="$root/.cache/archive"
scenarios=("$@")
if [ ${#scenarios[@]} -eq 0 ]; then
	while read -r scenario; do scenarios+=("$scenario"); done < <(sed -n 's/^scenario_\([a-z_]*\)() .*/\1/p' "$lab/in-lab.sh" | tr _ -)
fi

# Created here, as the user: the containers run as root and would own them.
mkdir -p "$out" "$root/.cache/lab-target"
# In the same Debian as the lab, so that they run there unchanged.
docker run --rm -v "$root:/src" -w /src -v freewheel-cargo-registry:/usr/local/cargo/registry \
	-e CARGO_TARGET_DIR=/src/.cache/lab-target -e CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-default}" rust:1.95.0-slim-trixie \
	cargo build --quiet --release --locked -p recording-archive -p bonding-receiver -p bonding-sender
"$lab/../build-apps.sh"
docker build -q -t freewheel-archive-lab "$lab" > /dev/null

failed=0
for scenario in "${scenarios[@]}"; do
	echo "== $scenario"
	rm -rf "${out:?}/$scenario"
	mkdir -p "$out/$scenario"
	# The server's disk is small and in memory: it can be filled.
	docker run --rm --tmpfs /server:size=64m -e KILLS_SEED="${KILLS_SEED:-$RANDOM}" \
		-v "$root/.cache/lab-target/release:/opt/freewheel:ro" -v "$root/.cache/lab-apps:/opt/freewheel-apps:ro" -v "$lab/in-lab.sh:/opt/in-lab.sh:ro" \
		-v "$out/$scenario:/out" freewheel-archive-lab /opt/in-lab.sh "$scenario" || failed=$((failed + 1))
done
echo
if [ "$failed" != 0 ]; then
	echo "$failed scenarios failed."
	exit 1
fi
echo "All good."
