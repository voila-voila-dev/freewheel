#!/usr/bin/env bash
# Builds the box's agent and the server for the labs' containers, into .cache/lab-apps/. Needs Bun, not Docker.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
case "$(uname -m)" in
	arm64 | aarch64) target=bun-linux-arm64 ;;
	*) target=bun-linux-x64 ;;
esac
cd "$root"
bun install --frozen-lockfile > /dev/null
for app in agent server; do
	bun build --compile --target="$target" --outfile ".cache/lab-apps/freewheel-$app" "apps/$app/src/index.ts" > /dev/null
done
