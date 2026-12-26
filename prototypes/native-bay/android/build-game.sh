#!/usr/bin/env bash
# Linux host. Build the actual game before Gradle sees any signing credentials.
set -euo pipefail
cd "$(dirname "$0")/.."
tools="${ANDROID_HOME:?Set ANDROID_HOME}/ndk/28.2.13676358/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CC_aarch64_linux_android="$tools/aarch64-linux-android24-clang"
export CXX_aarch64_linux_android="$tools/aarch64-linux-android24-clang++"
export AR_aarch64_linux_android="$tools/llvm-ar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC_aarch64_linux_android"
# Oboe links libc++ statically. Fail the build on unresolved imports, before
# Android's loader discovers them. Support 16 KiB page devices.
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS='-C link-arg=-Wl,-z,defs,-z,max-page-size=16384 -C link-arg=-lc++abi'
cargo build --release --locked --lib --target aarch64-linux-android --target-dir target
stage=target/android-stage
install -Dm644 target/aarch64-linux-android/release/libtetrilaunch_bay.so "$stage/jniLibs/arm64-v8a/libtetrilaunch_bay.so"
install -Dm644 ../../app/public/fonts/OFL.txt "$stage/assets/OFL.txt"
install -Dm644 -t "$stage/res/xml" ../../app/native/android/{backup_rules,data_extraction_rules}.xml
