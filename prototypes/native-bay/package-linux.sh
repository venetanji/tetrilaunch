#!/usr/bin/env bash
# Offline SteamOS playtest and a separate native Linux SteamPipe depot.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")"
dest="$PWD/target/ally"
mkdir -p "$dest/steam"
stage=$(mktemp -d "$dest/.linux.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT

# Build in a compatible SDK, or point the final link at a Debian 11 sysroot.
# Use its start files as well as its shared libraries.
link=()
if [[ -n ${STEAMOS_SYSROOT:-} ]]; then
    root=$(realpath "$STEAMOS_SYSROOT")
    lib="$root/usr/lib/x86_64-linux-gnu"
    [[ -f "$lib/Scrt1.o" && -f "$lib/libc.so" && -f "$lib/libpthread.so" ]] || {
        echo "Missing x86_64 development files or unresolved sysroot symlinks" >&2
        exit 1
    }
    link+=(-C "link-arg=--sysroot=$root" -C "link-arg=-B$lib/"
           -L "native=$lib" -L "native=$root/lib/x86_64-linux-gnu")
fi

check_abi() {
    local version
    version=$(readelf -V "$1" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
    echo "${1##*/} requires $version"
    if [[ $(printf '%s\n' "$version" GLIBC_2.31 | sort -V | tail -1) != GLIBC_2.31 ]]; then
        echo "Use a glibc 2.31 SDK or set STEAMOS_SYSROOT to a Debian 11 sysroot." >&2
        exit 1
    fi
}

# Leave the ordinary release executable runnable without a Steam client.
for channel in linux-unpacked Tetrilaunch; do
    args=()
    extra=()
    if [[ "$channel" == linux-unpacked ]]; then
        args+=(--features steam)
        extra+=(-C "link-arg=-Wl,-rpath,\$ORIGIN")
    fi
    cargo rustc --locked --release --bin tetrilaunch-bay "${args[@]}" \
        --message-format=json-render-diagnostics -- "${link[@]}" "${extra[@]}" > "$stage/build.json"
    exe=$(jq -ser '[.[] | select(.reason=="compiler-artifact" and .target.name=="tetrilaunch-bay" and .executable!=null)|.executable] | last' "$stage/build.json")
    out="$stage/$channel"
    mkdir "$out"
    install -m755 "$exe" "$out/tetrilaunch"
    install -m644 ../../app/public/fonts/OFL.txt "$out/"
    grep -q "Advanced Micro Devices X86-64" <<<"$(readelf -h "$exe")"
    check_abi "$exe"
    if [[ "$channel" == linux-unpacked ]]; then
        sdk=$(jq -ser '[.[] | select(.reason=="build-script-executed" and (.package_id|contains("steamworks-sys")))|.out_dir] | last' "$stage/build.json")
        install -m644 "$sdk/libsteam_api.so" "$out/"
        check_abi "$out/libsteam_api.so"
    fi
    env -u LD_LIBRARY_PATH ldd "$out/tetrilaunch" > "$stage/deps"
    if grep -q 'not found' "$stage/deps"; then cat "$stage/deps" >&2; exit 1; fi
    if [[ "$channel" == linux-unpacked ]]; then
        grep -Fq "libsteam_api.so => $out/libsteam_api.so " "$stage/deps"
    elif grep -q steam_api "$stage/deps"; then
        echo "Unexpected Steam dependency in standalone build" >&2
        exit 1
    fi
done

archive=Tetrilaunch-SteamOS.tar.gz
tar -C "$stage" -czf "$stage/$archive" Tetrilaunch
tar -tzf "$stage/$archive"
# The depot mapping is recursive. Refuse stale files, symlinks and subdirectories.
depot="$dest/steam/linux-unpacked"
mkdir -p "$depot"
if [[ -L "$depot" || -n $(find "$depot" -mindepth 1 ! \( -type f \( -name tetrilaunch -o -name libsteam_api.so -o -name OFL.txt \) \) -print -quit) ]]; then
    echo "Refusing to stage a mixed Linux depot in $depot" >&2
    exit 1
fi
mv "$stage/linux-unpacked/"* "$depot/"
mv -T "$stage/$archive" "$dest/$archive"
sha256sum "$dest/$archive" "$depot/tetrilaunch"
