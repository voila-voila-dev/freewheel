#!/bin/sh
# Builds the app for the simulator, without a signature.
set -eu
cd "$(dirname "$0")"
exec xcodebuild -project Freewheel.xcodeproj -scheme Freewheel -destination 'generic/platform=iOS Simulator' \
	-derivedDataPath ../../.cache/ios-build -quiet CODE_SIGNING_ALLOWED=NO "${1:-build}"
