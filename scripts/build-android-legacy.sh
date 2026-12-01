#!/usr/bin/env bash
set -euo pipefail

# Builds the Java interface and Rust JNI engine for Android 4.4+.
# NDK r25 is required because newer NDKs dropped API 19 support.
# ARMv7 targets Android 4.4 (API 19); ARM64 starts at Android 5.0 (API 21).

cd "$(dirname "$0")/.."

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "cargo-ndk is required: cargo install cargo-ndk --locked" >&2
    exit 1
fi
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    for candidate in \
        "$ANDROID_HOME/ndk/25.2.9519653" \
        "$ANDROID_HOME/ndk-bundle"; do
        if [ -n "${candidate:-}" ] && [ -d "$candidate" ]; then
            export ANDROID_NDK_HOME="$candidate"
            break
        fi
    done
fi
[ -n "${ANDROID_NDK_HOME:-}" ] && [ -d "$ANDROID_NDK_HOME" ] \
    || { echo "ANDROID_NDK_HOME or \$ANDROID_HOME/ndk is required" >&2; exit 1; }

rustup target add armv7-linux-androideabi aarch64-linux-android

JNI_LIBS="$PWD/android-legacy/app/src/main/jniLibs"
rm -rf "$JNI_LIBS"
mkdir -p "$JNI_LIBS/armeabi-v7a" "$JNI_LIBS/arm64-v8a"

cargo ndk -t armeabi-v7a --platform 19 -o "$JNI_LIBS" build --release --lib \
    --no-default-features --features cpu,server
cargo ndk -t arm64-v8a --platform 21 -o "$JNI_LIBS" build --release --lib \
    --no-default-features --features cpu,server

test -f "$JNI_LIBS/armeabi-v7a/libtaikyokushogi.so"
test -f "$JNI_LIBS/arm64-v8a/libtaikyokushogi.so"
echo "Android JNI libraries: ARM32 and ARM64 ready"
