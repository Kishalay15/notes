#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_HOME:?Set ANDROID_HOME}/ndk/27.2.12479018}"
out=android/app/build/generated/notey
cargo ndk -P 26 -t arm64-v8a -t x86_64 -o "$out/jni" build --release --target-dir target/android-beta --locked -p notey-ffi
cargo build --locked -p notey-ffi --features cli --bin uniffi-bindgen
target/debug/uniffi-bindgen generate --library "$out/jni/arm64-v8a/libnotey_ffi.so" --language kotlin --out-dir "$out/kotlin" --no-format --metadata-no-deps
