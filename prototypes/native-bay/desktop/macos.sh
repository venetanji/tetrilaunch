#!/usr/bin/env bash
# No credential handling in PRs. Real distribution fails closed on a
# missing Developer ID, an absent ticket or a failed Gatekeeper check.
set -euo pipefail
cd "$(dirname "$0")/../../../app/desktop/release"
version=$(node -p 'require("../package.json").version')
temp=$(mktemp -d "$RUNNER_TEMP/tetrilaunch.XXXXXX")
keychain="$temp/build.keychain-db"
cleanup() {
    if [[ -f $keychain ]]; then security delete-keychain "$keychain"; fi
    rm -rf -- "$temp"
}
trap cleanup EXIT
identity=-
flags=(--force)
if [[ $1 == distribution ]]; then
    : "${MACOS_CERTIFICATE:?}" "${MACOS_CERTIFICATE_PASSWORD:?}" "${MACOS_SIGNING_IDENTITY:?}"
    : "${ASC_API_KEY_P8:?}" "${ASC_API_KEY_ID:?}" "${ASC_API_ISSUER_ID:?}"
    identity="Developer ID Application: $MACOS_SIGNING_IDENTITY"
    flags+=(--timestamp --options runtime)
    api="$temp/AuthKey_$ASC_API_KEY_ID.p8"
    printf '%s' "$ASC_API_KEY_P8" | base64 -D > "$api"
    printf '%s' "$MACOS_CERTIFICATE" | base64 -D > "$temp/developer.p12"
    password=$(openssl rand -hex 32)
    security create-keychain -p "$password" "$keychain"
    security set-keychain-settings -lut 4800 "$keychain"
    security unlock-keychain -p "$password" "$keychain"
    security import "$temp/developer.p12" -k "$keychain" -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
    security set-key-partition-list -S apple-tool:,apple: -k "$password" "$keychain" >/dev/null
    security list-keychains -d user -s "$keychain" login.keychain-db
elif [[ $1 != preview ]]; then
    exit 1
fi

notarize() {
    xcrun notarytool submit "$1" --key "$api" --key-id "$ASC_API_KEY_ID" \
        --issuer "$ASC_API_ISSUER_ID" --wait
    xcrun stapler staple "$2"
    xcrun stapler validate "$2"
}

for arch in x64 arm64; do
    dir=mac
    if [[ $arch == arm64 ]]; then
        if [[ ${STEAM_DEPOT_BUILD:-false} == true ]]; then break; fi
        dir=mac-arm64
    fi
    app="$dir/Tetrilaunch.app"
    sdk="$app/Contents/MacOS/libsteam_api.dylib"
    if [[ ${STEAM_DEPOT_BUILD:-false} == true ]]; then
        codesign --sign "$identity" "${flags[@]}" "$sdk"
    fi
    codesign --sign "$identity" "${flags[@]}" "$app"
    codesign --verify --deep --strict --all-architectures "$app"
    if [[ ${STEAM_DEPOT_BUILD:-false} == true ]]; then
        game="$app/Contents/MacOS/Tetrilaunch"
        for binary in "$game" "$sdk"; do
            lipo "$binary" -verify_arch x86_64 arm64
            lipo -info "$binary"
        done
        for cpu in x86_64 arm64; do
            otool -arch "$cpu" -L "$game" | grep -F '@executable_path/libsteam_api.dylib'
        done
    fi
    if [[ $1 == distribution ]]; then
        ditto -c -k --keepParent "$app" "$temp/$arch.zip"
        notarize "$temp/$arch.zip" "$app"
        spctl --assess --type execute --verbose=4 "$app"
    fi
    if [[ ${STEAM_DEPOT_BUILD:-false} != true ]]; then
        dmg="Tetrilaunch-$version-mac-$arch.dmg"
        ln -s /Applications "$dir/Applications"
        hdiutil create -srcfolder "$dir" -volname "Tetrilaunch $version" -format UDZO "$dmg"
        hdiutil verify "$dmg"
        if [[ $1 == distribution ]]; then
            codesign --force --sign "$identity" --timestamp "$dmg"
            notarize "$dmg" "$dmg"
        fi
    fi
done
