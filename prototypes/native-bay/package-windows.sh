#!/usr/bin/env bash
# Produce an independent handheld test and a separate SteamPipe content root.
# No login, release tagging, publishing or changes to the Electron packages.
set -euo pipefail
cd "$(dirname "$0")"
target=x86_64-pc-windows-gnu
dest="$PWD/target/ally"
mkdir -p "$dest"
stage=$(mktemp -d "$dest/.package.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
# GNU Rust asks for the GCC runtime by name. LLVM-MinGW supplies the
# equivalent static compiler-rt and unwind archives under different names.
link=()
cc=${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}
runtime=$("$cc" -print-libgcc-file-name)
if [[ "$runtime" == *libclang_rt.builtins* ]]; then
    mkdir "$stage/lib"
    ln -s "$runtime" "$stage/lib/libgcc.a"
    ln -s "$("$cc" -print-file-name=libunwind.a)" "$stage/lib/libgcc_eh.a"
    link+=(-L "native=$stage/lib")
fi
for channel in standalone steam; do
    args=()
    if [[ "$channel" == steam ]]; then args+=(--features steam); fi
    cargo rustc --bin tetrilaunch-bay --locked --release --target "$target" "${args[@]}" --message-format=json-render-diagnostics -- "${link[@]}" > "$stage/build.json"
    exe=$(jq -r 'select(.reason=="compiler-artifact" and .target.name=="tetrilaunch-bay" and .executable!=null)|.executable' "$stage/build.json")
    [[ -s "$exe" ]]
    root="$stage/$channel"
    mkdir "$root"
    cp "$exe" "$root/Tetrilaunch.exe"
    cp ../../app/public/fonts/OFL.txt "$root/OFL.txt"
    objdump -p "$exe" | awk '/DLL Name:/ {print tolower($3)}' > "$stage/imports"
    grep -qx kernel32.dll "$stage/imports"
    if grep -Eq '^(libgcc|libstdc|libwinpthread|libunwind|libc\+\+)' "$stage/imports"; then
        echo "Unexpected compiler runtime in $channel" >&2
        cat "$stage/imports" >&2
        exit 1
    fi
    if [[ "$channel" == steam ]]; then
        grep -qx steam_api64.dll "$stage/imports"
        sdk=$(jq -r 'select(.reason=="build-script-executed" and (.package_id|contains("steamworks-sys")))|.out_dir' "$stage/build.json")
        cp "$sdk/steam_api64.dll" "$root/"
        # The depot script uses win-unpacked/* recursively. Never pick up
        # unrelated files, local saves or steam_appid.txt from another run.
        mkdir -p "$dest/steam"
        output="$dest/steam/win-unpacked"
        mkdir -p "$output"
        if [[ -n $(find "$output" -mindepth 1 ! -name Tetrilaunch.exe ! -name steam_api64.dll ! -name OFL.txt -print -quit) ]]; then
            echo "Unexpected file in $output. Refusing to stage a mixed depot." >&2
            exit 1
        fi
        mv "$root/"* "$output/"
    else
        if grep -q steam "$stage/imports"; then exit 1; fi
        zip -qj "$stage/Tetrilaunch-Windows.zip" "$root/"*
        unzip -tq "$stage/Tetrilaunch-Windows.zip"
        mv "$stage/Tetrilaunch-Windows.zip" "$dest/"
    fi
done
sha256sum "$dest/Tetrilaunch-Windows.zip" "$dest/steam/win-unpacked/Tetrilaunch.exe"
