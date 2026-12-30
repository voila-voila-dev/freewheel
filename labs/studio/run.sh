#!/usr/bin/env bash
# The live over bad links, from a box to a platform (docs/technical/plans/m2.md, step 6): ffmpeg films, our transport or
# SRTLA carries it over emulated cellular links, the studio makes the live, ffmpeg stands for the platform. The live must
# never stop, whatever is cut or killed.
#   run.sh [scenario…]      every scenario of in-lab.sh by default
# Needs Docker, with privileged containers (network namespaces). Everything stays in .cache/studio/. Nothing leaves
# this machine.
set -euo pipefail

lab=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$lab/../.." && pwd)
out="$root/.cache/studio"
scenarios=("$@")
if [ ${#scenarios[@]} -eq 0 ]; then
	while read -r scenario; do scenarios+=("$scenario"); done < <(sed -n 's/^scenario_\([a-z_]*\)() .*/\1/p' "$lab/in-lab.sh" | tr _ -)
fi

# Created here, as the user: the containers run as root and would own them.
mkdir -p "$out" "$root/.cache/lab-target"
# In the same Debian as the lab, so that they run there unchanged.
docker run --rm -v "$root:/src" -w /src -v freewheel-cargo-registry:/usr/local/cargo/registry \
	-e CARGO_TARGET_DIR=/src/.cache/lab-target rust:1.95.0-slim-trixie \
	sh -c "apt-get update -qq && apt-get install --yes -qq --no-install-recommends libx264-dev > /dev/null \
		&& cargo build --quiet --release --locked -p freewheel-studio -p bonding-receiver -p bonding-sender -p freewheel-noise \
		&& cargo build --quiet --release --locked -p packet-capture --bin frame-times"
docker build -q --target lab -t freewheel-srtla-lab "$root/labs/srtla-capture" > /dev/null

failed=0
for scenario in "${scenarios[@]}"; do
	echo "== $scenario"
	rm -rf "${out:?}/$scenario"
	mkdir -p "$out/$scenario"
	docker run --rm --privileged -v "$root/.cache/lab-target/release:/opt/freewheel:ro" -v "$lab:/opt/studio-lab:ro" \
		-v "$out/$scenario:/out" --entrypoint /opt/studio-lab/in-lab.sh freewheel-srtla-lab "$scenario" || failed=$((failed + 1))
done
echo
if [ "$failed" != 0 ]; then
	echo "$failed scenarios failed."
	exit 1
fi
echo "All good."
