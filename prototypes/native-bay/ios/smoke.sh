#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${RUNNER_TEMP:-"$PWD/target"}/ios-simulator
mkdir -p "$out/smoke"
# Device-specific runtime IDs can include suffixes like iPhone19,1.
# Read the runtime version from simctl instead of parsing its identifier.
udid=$(xcrun simctl list -j | python3 -c '
import json, sys
inventory = json.load(sys.stdin)
phones = []
for runtime in inventory["runtimes"]:
    if not runtime["isAvailable"] or not runtime["name"].startswith("iOS "):
        continue
    version = tuple(map(int, runtime["version"].split(".")))
    for device in inventory["devices"].get(runtime["identifier"], []):
        if device["isAvailable"] and device["name"].startswith("iPhone"):
            phones.append((version, device["name"] == "iPhone 17", device["udid"]))
if not phones:
    sys.exit("No iPhone simulator installed")
print(max(phones)[-1])')
xcrun simctl bootstatus "$udid" -b
xcrun simctl install "$udid" "$out/products/Tetrilaunch.app"
log="$out/smoke/console.log"
xcrun simctl launch --console "$udid" com.tetrilaunch.game --song-run --test-idle-frames >"$log" 2>&1 &
console=$!
trap 'xcrun simctl terminate "$udid" com.tetrilaunch.game || true' EXIT
for ((i=0; i<90; i++)); do
    if grep -F 'Tetrilaunch advanced without input:' "$log"; then
        kill -0 "$console"
        xcrun simctl io "$udid" screenshot "$out/smoke/first-frame.png"
        python3 ios/verify-frame.py "$log" "$out/smoke/first-frame.png"
        exit 0
    fi
    kill -0 "$console" 2>/dev/null || break
    sleep 1
done
xcrun simctl io "$udid" screenshot "$out/smoke/stalled.png" || true
cat "$log" >&2
echo "::error::The simulator did not sustain 30 frames and four timer changes without touch input." >&2
exit 1
