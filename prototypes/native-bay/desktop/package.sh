#!/usr/bin/env bash
# CI builds the executable from the locked Rust project. Direct downloads
# never link Steam. Only a requested Steam dispatch stages a depot.
set -euo pipefail
cd "$(dirname "$0")/.."
node ../../app/desktop/scripts/check-version.mjs
version=$(node -p 'require("../../app/package.json").version' | tr -d '\r')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
out=../../app/desktop/release
icons=../../app/desktop/build
notice=../../app/public/fonts/OFL.txt
mkdir -p "$out" target
stage=$(mktemp -d target/desktop.XXXXXX)
trap 'rm -rf -- "$stage"' EXIT
steam=${STEAM_DEPOT_BUILD:-false}

# Like package-windows.sh, get the redistributable from this exact Cargo
# invocation. Don't glob cached outputs or copy a developer SDK directory.
build() {
    local target=$1
    local flags=(--locked --release)
    if [[ $steam == true ]]; then flags+=(--features steam); fi
    # Only the packaged Windows executable needs the GUI subsystem. Keep
    # the standard main entry point and avoid passing linker options to
    # dependencies, debug tools, or the mobile library that includes main.rs.
    local command=build
    if [[ $target == x86_64-pc-windows-msvc ]]; then
        command=rustc
        flags+=(-- -C link-arg=-SUBSYSTEM:WINDOWS -C link-arg=-ENTRY:mainCRTStartup)
    fi
    cargo "$command" --target "$target" --bin tetrilaunch-bay \
        --message-format=json-render-diagnostics "${flags[@]}" > "$stage/build.json"
    exe=$(jq -ser '[.[] | select(.reason=="compiler-artifact" and .target.name=="tetrilaunch-bay" and .executable!=null)|.executable] | last' "$stage/build.json" | tr -d '\r')
    if [[ $steam == true ]]; then
        sdk=$(jq -ser '[.[] | select(.reason=="build-script-executed" and (.package_id|contains("steamworks-sys")))|.out_dir] | last' "$stage/build.json" | tr -d '\r')
    fi
}

case "$RUNNER_OS" in
Windows)
    # Direct installs must launch on machines without the MSVC runtime.
    export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static"
    build x86_64-pc-windows-msvc
    mkdir "$out/win-unpacked"
    cp "$(cygpath -u "$exe")" "$out/win-unpacked/Tetrilaunch.exe"
    cp "$notice" "$out/win-unpacked/"
    if [[ $steam == true ]]; then
        cp "$(cygpath -u "$sdk")/steam_api64.dll" "$out/win-unpacked/"
    else
        nsis='/c/Program Files (x86)/NSIS/makensis.exe'
        if [[ ! -f $nsis ]]; then choco install nsis --yes --no-progress; fi
        MSYS2_ARG_CONV_EXCL='*' "$nsis" "/DVERSION=$version" desktop/installer.nsi
        test -s "$out/Tetrilaunch-$version-win-x64-setup.exe"
    fi
    ;;
Linux)
    # Use the existing installer-independent build and both of its glibc
    # 2.31 / ldd gates. Mount the hosted toolchain without its credentials.
    docker run --rm -v "$(rustc --print sysroot):/rust:ro" \
        -v "$(cd ../.. && pwd):/src" -w /src/prototypes/native-bay \
        ubuntu:20.04 bash -euc '
            export DEBIAN_FRONTEND=noninteractive PATH=/rust/bin:$PATH
            apt-get update -qq
            apt-get install --no-install-recommends -y build-essential ca-certificates \
                pkg-config libasound2-dev libudev-dev jq
            ./package-linux.sh
        '
    if [[ $steam == true ]]; then
        cp -R target/ally/steam/linux-unpacked "$out/"
    else
        sudo apt-get update -qq
        sudo apt-get install -y squashfs-tools
        tar -xzf target/ally/Tetrilaunch-SteamOS.tar.gz -C "$stage"
        app="$stage/Tetrilaunch"
        ln -s tetrilaunch "$app/AppRun"
        cp "$icons/icons/256x256.png" "$app/tetrilaunch.png"
        ln -s tetrilaunch.png "$app/.DirIcon"
        cat > "$app/tetrilaunch.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=Tetrilaunch
Exec=tetrilaunch
Icon=tetrilaunch
Categories=Game;
X-AppImage-Version=$version
ENTRY
        # Pinned upstream type-2 runtime followed by the AppDir squashfs.
        curl -fLsS --retry 3 -o "$stage/runtime" \
            https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
        echo "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d  $stage/runtime" | sha256sum -c -
        mksquashfs "$app" "$stage/root.squashfs" -noappend -all-root -comp zstd -no-progress
        image="$out/Tetrilaunch-$version-linux-x86_64.AppImage"
        cat "$stage/runtime" "$stage/root.squashfs" > "$image"
        chmod +x "$image"
        absolute="$PWD/$image"
        (cd "$stage" && "$absolute" --appimage-extract)
        cmp "$stage/squashfs-root/AppRun" "$app/tetrilaunch"
    fi
    ;;
macOS)
    mkdir "$stage/game.iconset"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" "$icons/icon.png" --out "$stage/game.iconset/icon_${size}x${size}.png" >/dev/null
        sips -z "$((2*size))" "$((2*size))" "$icons/icon.png" --out "$stage/game.iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$stage/game.iconset"
    for arch in x86_64 aarch64; do
        rustup target add "$arch-apple-darwin"
        build "$arch-apple-darwin"
        # Steam installs one bundle. Patch each thin binary before joining
        # them so neither slice retains a build-machine SDK path.
        if [[ $steam == true ]]; then
            thin="$stage/$arch"
            install -m755 "$exe" "$thin"
            dep=$(otool -L "$thin" | awk '/libsteam_api.dylib/ {print $1}')
            test -n "$dep"
            install_name_tool -change "$dep" '@executable_path/libsteam_api.dylib' "$thin"
            if [[ $arch == x86_64 ]]; then continue; fi
            lipo -create "$stage/x86_64" "$stage/aarch64" -output "$stage/Tetrilaunch"
            exe="$stage/Tetrilaunch"
        fi
        dir=mac
        if [[ $steam != true && $arch == aarch64 ]]; then dir=mac-arm64; fi
        contents="$out/$dir/Tetrilaunch.app/Contents"
        mkdir "$out/$dir"
        mkdir -p "$contents/MacOS" "$contents/Resources"
        install -m755 "$exe" "$contents/MacOS/Tetrilaunch"
        cp "$stage/game.icns" "$notice" "$contents/Resources/"
        sed "s/@VERSION@/$version/g" desktop/Info.plist > "$contents/Info.plist"
        plutil -lint "$contents/Info.plist"
        if [[ $steam == true ]]; then
            cp "$sdk/libsteam_api.dylib" "$contents/MacOS/"
        fi
    done
    ;;
*) exit 1 ;;
esac
