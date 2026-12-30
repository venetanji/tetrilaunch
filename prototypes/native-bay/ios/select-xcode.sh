#!/bin/bash
# Use the hosted image's stable default, never a newer beta or RC by filename.
set -euo pipefail
sudo xcode-select -s /Applications/Xcode.app/Contents/Developer
xcodebuild -version
sdk=$(xcrun --sdk iphoneos --show-sdk-version)
echo "iPhoneOS SDK $sdk"
if [[ ! $sdk =~ ^[0-9]+[.] ]] || (( ${sdk%%.*} < 27 )); then
    echo "::error::The Rust game needs the iOS 27 SDK or later for App Store delivery."
    exit 1
fi
