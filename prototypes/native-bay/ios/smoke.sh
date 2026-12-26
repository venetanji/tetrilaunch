#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
out=${RUNNER_TEMP:-"$PWD/target"}/ios-simulator
mkdir -p "$out/smoke"
udid=$(xcrun simctl list devices available -j | python3 -c '
import json,sys
devices = json.load(sys.stdin)["devices"]
phones = [(tuple(map(int, os.split("iOS-")[1].split("-"))), d["udid"])
          for os, group in devices.items() if "iOS-" in os
          for d in group if d["name"].startswith("iPhone")]
if not phones:
    sys.exit("No iPhone simulator installed")
print(max(phones)[1])')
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
cat "$log" >&2
echo "::error::The simulator did not sustain 30 frames and four timer changes without touch input." >&2
exit 1
