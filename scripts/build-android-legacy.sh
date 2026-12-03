#!/usr/bin/env bash
set -euo pipefail

# Builds the Java interface and Rust JNI engine for Android 4.4+.
# NDK r25 is required because newer NDKs dropped API 19 support.
# ARMv7 targets Android 4.4 (API 19); ARM64 starts at Android 5.0 (API 21).

cd "$(dirname "$0")/.."

# The APK packages the same built frontend as the web deployment (web/dist is
# wired into the Gradle assets). CI checks it out committed; build it here when
# it is missing so a local APK never falls back to a blank WebView.
if [ ! -f web/dist/index.html ]; then
    if [ -d web/node_modules ] && command -v npm >/dev/null 2>&1; then
        (cd web && npm run build)
    else
        echo "web/dist/index.html is missing: run (cd web && npm ci && npm run build)" >&2
        exit 1
    fi
fi

if ! command -v cargo-ndk >/dev/null 2>&1; then
    echo "cargo-ndk is required: cargo install cargo-ndk --locked" >&2
    exit 1
fi
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    for candidate in \
        "${ANDROID_NDK_ROOT:-}" \
        "${HOME:-}/Android/ndk/android-ndk-r25c" \
        "${ANDROID_HOME:-}/ndk/25.2.9519653" \
        "${HOME:-}/Android/Sdk/ndk/25.2.9519653" \
        "${ANDROID_HOME:-}/ndk-bundle"; do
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

# Android's loader resolves every non-weak undefined symbol at dlopen() time.
# `epoll_create1` and `dl_iterate_phdr` only exist in bionic from API 21, so a
# library that still references them aborts on KitKat with
# "cannot locate symbol ...". src/android_compat.rs defines both; fail the
# build if a future std/dependency change reintroduces the unresolved imports.
check_android_symbols() {
    local lib="$1" readelf missing sym
    # llvm-readelf is a symlink to llvm-readobj in NDK r25, so do not filter
    # on -type f here.
    readelf="$(find "$ANDROID_NDK_HOME/toolchains/llvm/prebuilt" \
        -maxdepth 4 -name llvm-readelf -print -quit 2>/dev/null || true)"
    if [ -z "$readelf" ]; then
        echo "    warning: llvm-readelf not found; skipping API-19 symbol check" >&2
        return 0
    fi
    missing="$("$readelf" -Ws "$lib" \
        | awk '$7 == "UND" && $5 == "GLOBAL" {print $8}' \
        | sed 's/@.*//' | sort -u)"
    for sym in epoll_create1 dl_iterate_phdr; do
        if printf '%s\n' "$missing" | grep -qx "$sym"; then
            echo "✗ $lib: unresolved $sym (Android 4.4 dlopen would fail)" >&2
            return 1
        fi
    done
}

check_android_symbols "$JNI_LIBS/armeabi-v7a/libtaikyokushogi.so"
check_android_symbols "$JNI_LIBS/arm64-v8a/libtaikyokushogi.so"

echo "Android JNI libraries: ARM32 and ARM64 ready"
