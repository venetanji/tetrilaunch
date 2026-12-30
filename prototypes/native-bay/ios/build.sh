#!/bin/bash
# Run on an Apple Silicon Mac with Xcode, rustup and XcodeGen.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
  device|archive) target=aarch64-apple-ios; sdk=iphoneos; platform=iOS ;;
  simulator) target=aarch64-apple-ios-sim; sdk=iphonesimulator; platform="iOS Simulator" ;;
  *) echo "Usage: ios/build.sh device|simulator|archive" >&2; exit 2 ;;
esac
out=${RUNNER_TEMP:-"$PWD/target"}/ios-$1
mkdir -p "$out"
version=$(python3 -c 'import json; print(json.load(open("../../app/package.json"))["version"].split("-")[0])')
build=${GITHUB_RUN_NUMBER:-1}

rustup target add "$target"
export IPHONEOS_DEPLOYMENT_TARGET=15.0
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
# The application provides the Swift store symbol when Xcode links the archive.
# Do not link the Android cdylib as a separate Apple product.
cargo rustc --release --locked --lib --crate-type staticlib --target "$target"
cp "$CARGO_TARGET_DIR/$target/release/libtetrilaunch_bay.a" ios/{main.m,StoreBridge.swift,GameScene.swift,project.yml} "$out"
python3 ios/resources.py "$out" "$1"
cd "$out"
xcodegen generate --spec project.yml
args=(-project Tetrilaunch.xcodeproj -scheme Tetrilaunch -configuration Release
      -sdk "$sdk" -destination "generic/platform=$platform" -derivedDataPath "$out/DerivedData"
      ARCHS=arm64 MARKETING_VERSION="$version" CURRENT_PROJECT_VERSION="$build")
if [[ $1 == archive ]]; then
    xcodebuild archive "${args[@]}" -archivePath "$RUNNER_TEMP/Tetrilaunch.xcarchive" \
        -allowProvisioningUpdates -authenticationKeyPath "$HOME/private_keys/AuthKey_$ASC_API_KEY_ID.p8" \
        -authenticationKeyID "$ASC_API_KEY_ID" -authenticationKeyIssuerID "$ASC_API_ISSUER_ID" \
        DEVELOPMENT_TEAM="$APPLE_TEAM_ID"
    app="$RUNNER_TEMP/Tetrilaunch.xcarchive/Products/Applications/Tetrilaunch.app"
else
    if [[ $1 == device ]]; then
        args+=(CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO)
    fi
    xcodebuild build "${args[@]}" CONFIGURATION_BUILD_DIR="$out/products"
    app="$out/products/Tetrilaunch.app"
fi

# Verify what Xcode actually packaged without emitting the SDK key.
python3 - "$app/Info.plist" <<'PYTHON'
from pathlib import Path
import os
import plistlib
import sys

plist = plistlib.loads(Path(sys.argv[1]).read_bytes())
sdk = plist["DTSDKName"]
if int(sdk.split(".")[0].removeprefix("iphonesimulator").removeprefix("iphoneos")) < 27:
    sys.exit(f"Unexpected packaged SDK: {sdk}")
print(f"Verified packaged SDK: {sdk}")
if plist.get("ITSAppUsesNonExemptEncryption") is not False:
    sys.exit("Review the export compliance setting before shipping")
manifest = plist["UIApplicationSceneManifest"]
configs = manifest["UISceneConfigurations"]["UIWindowSceneSessionRoleApplication"]
if manifest["UIApplicationSupportsMultipleScenes"] or configs[0]["UISceneDelegateClassName"] != "TetrilaunchSceneDelegate":
    sys.exit("The packaged app must use the game window scene")
if plist.get("RevenueCatAPIKey", "") != os.environ.get("VITE_REVENUECAT_IOS_KEY", ""):
    sys.exit("The iOS store configuration did not survive packaging")
PYTHON
test -x "$app/Tetrilaunch"
test -s "$app/Assets.car"
plutil -lint "$app/PrivacyInfo.xcprivacy"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = com.tetrilaunch.game
test "$(plutil -extract CFBundleShortVersionString raw "$app/Info.plist")" = "$version"
test "$(plutil -extract CFBundleVersion raw "$app/Info.plist")" = "$build"
xcrun lipo "$app/Tetrilaunch" -verify_arch arm64
