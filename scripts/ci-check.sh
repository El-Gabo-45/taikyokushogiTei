#!/usr/bin/env bash
# Local mirror of .github/workflows/ci.yml — run before every push.
#
#   bash scripts/ci-check.sh        # or: make ci-local
#
# What it runs (same commands as CI):
#   1. rustup update stable        -> toolchain sync with CI (anti clippy-drift)
#   2. cargo fmt --check           -> 'test' job
#   3. cargo clippy -D warnings    -> 'test' job
#   4. cargo check --all-targets   -> 'test' job (+ GPU feature build, compile only)
#   5. USI protocol smoke test     -> 'test' job
#   6. lib/doc/smoke/server_api    -> 'test' job
#   7. deploy/ self-checks + metadata -> 'test' job (release versions, doc links)
#   8. web (vitest/build/lint)     -> 'web-build' job (skipped without node_modules)
#   9. Biome                       -> 'biome' job
#  10. Android legacy JNI/APK      -> 'android-legacy' job (full APK needs SDK/NDK/Gradle)
#  11. ruff + pyright              -> 'python-lint' job (Ruff needs python-setup;
#                                     Pyright also needs training dependencies)
#  12. Tauri native compile        -> tauri.yml (skipped without cargo-tauri)
#  13. docker compose/build        -> CI/release container jobs (skipped without Docker)
#
# Deliberately NOT run locally (delegated to CI, which has its own caches):
#   - 'msrv' (needs a second Rust toolchain installed)
#   - 'pyo3' and 'nnue-python' (maturin wheel + torch matrix)
#   - 'build' release job
#
# NOTE: there is NO `cargo clean` here on purpose. CI builds *with* caches
# (actions/cache on target/), so a clean local build is not "more CI-like" —
# it is just minutes of recompiling for nothing.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n==> %s\n' "$1"; }

# 0) System C compiler (cc). Rust needs `cc` to link native dependencies
#    (e.g. parking_lot_core, libc, zstd-sys, rusqlite). Without it every
#    `cargo build/check/clippy/test` fails with "linker 'cc' not found".
if ! command -v cc >/dev/null 2>&1; then
    step "Installing system C compiler (build-essential) — Rust needs cc to link"
    if command -v apt-get >/dev/null 2>&1; then
        sudo apt-get update -qq && sudo apt-get install -y -qq build-essential pkg-config
    elif command -v apk >/dev/null 2>&1; then
        sudo apk add --no-cache build-base
    elif command -v yum >/dev/null 2>&1; then
        sudo yum install -y gcc
    else
        echo "    ERROR: 'cc' not found and no supported package manager detected." >&2
        echo "    Please install a C compiler (e.g. build-essential on Ubuntu/Debian) and re-run." >&2
        exit 1
    fi

    step "32-bit desktop Rust targets (Rust-supported i686)"
    rustup target add i686-unknown-linux-gnu >/dev/null 2>&1
    if [ -d /etc/apt ] && [ ! -f /usr/include/i386-linux-gnu/bits/libc-header-start.h ]; then
        sudo -A apt-get update -qq && sudo -A apt-get install -y -qq gcc-multilib
    fi
    cargo check --target i686-unknown-linux-gnu --bins --features server
fi

# 1) Toolchain sync. The #1 cause of "passed locally, failed in CI" is clippy
#    drift: CI installs the latest stable on every run while a stale local
#    toolchain lags behind (this repo was bitten by clippy 1.96 vs 1.100).
#    `rustup update stable` REPLACES the existing stable toolchain in place —
#    it does not install a second one. Falls back gracefully when offline.
step "rustup update stable (sync clippy/rustc with CI)"
if rustup update stable >/dev/null 2>&1; then
    echo "    toolchain up to date"
else
    echo "    (offline or rustup unavailable — using the installed toolchain)"
fi
rustc --version
cargo clippy --version

# Keep deploy/ and scripts/ automation parseable even when optional linters
# are not installed locally.
step "automation syntax: shell and Python scripts"
for script in scripts/*.sh deploy/*.sh; do
    bash -n "$script"
done
python3 - <<'PY'
import ast
from pathlib import Path

for directory in ("scripts", "deploy"):
    for path in Path(directory).glob("*.py"):
        ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
PY

# 2-6) Rust gates, exactly as the CI 'test' job runs them.
step "cargo fmt --check"
cargo fmt --check

step "cargo clippy --all-targets --features server -- -D warnings"
cargo clippy --all-targets --features server -- -D warnings

step "cargo check --all-targets --features server"
cargo check --all-targets --features server

step "cargo check GPU features (compile only, no GPU needed)"
cargo check --all-targets --features "server,gpu-detect,gpu-wgpu"

step "USI protocol smoke test"
cargo build --bin taikyokushogi-usi
{
    printf 'usi\n';    sleep 2
    printf 'isready\n'; sleep 2
    printf 'position startpos\ngo depth 1\n'; sleep 20
    printf 'quit\n'
} | ./target/debug/taikyokushogi-usi > usi_smoke.log
grep -q '^id name TaikyokuShogi' usi_smoke.log
grep -q '^usiok$' usi_smoke.log
grep -q '^readyok$' usi_smoke.log
grep -q '^bestmove ' usi_smoke.log
rm -f usi_smoke.log
echo "    usiok/readyok/bestmove OK"

step "cargo test (lib + doc + smoke + server_api)"
cargo test --features server --lib
cargo test --features server --doc
cargo test --test smoke
cargo test --features server --test server_api

# 7) deploy/ is part of the gate, not a folder of unrun scripts. The
#    self-checks use temporary fixtures and take a few seconds.
step "deploy tool self-checks"
python3 deploy/tk_selfcheck.py --jobs 4

step "deploy: release manifests and documentation"
if [ -n "${TK_RELEASE_RECOVERY_VERSION:-}" ]; then
    python3 deploy/tk_releasecheck.py \
        --expect "$TK_RELEASE_RECOVERY_VERSION" --allow-stale-tauri
else
    python3 deploy/tk_releasecheck.py
fi
python3 deploy/tk_doclinks.py

# 7b) Sync documentation versions to match Cargo.toml (source of truth).
#     This keeps docs/STRENGTH.md and docs/LIBRARY.md in lockstep with the
#     crate version so a release never ships stale doc references.
step "sync docs versions with Cargo.toml"
DOCS_CUR="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
DOCS_MM="$(printf '%s' "$DOCS_CUR" | cut -d. -f1-2)"
DOCS_TODAY="$(date +%F)"

if [ -f docs/STRENGTH.md ]; then
    # Intro paragraph: "measured with engine version `X.Y.Z` on YYYY-MM-DD"
    sed -i "s/engine version \`[0-9]*\.[0-9]*\.[0-9]*\`/engine version \`$DOCS_CUR\`/" docs/STRENGTH.md
    sed -i "s/on [0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\}/on $DOCS_TODAY/" docs/STRENGTH.md
    # Elo-report header: "Ladder measured YYYY-MM-DD (X.Y.Z)"
    sed -i "s/Ladder measured [0-9]\{4\}-[0-9]\{2\}-[0-9]\{2\} ([0-9]*\.[0-9]*\.[0-9]*)/Ladder measured $DOCS_TODAY ($DOCS_CUR)/" docs/STRENGTH.md
    echo "    docs/STRENGTH.md synced to $DOCS_CUR ($DOCS_TODAY)"
fi

if [ -f docs/LIBRARY.md ]; then
    sed -i 's/taikyokushogi = "[0-9]*\.[0-9]*"/taikyokushogi = "'"$DOCS_MM"'"/' docs/LIBRARY.md
    echo "    docs/LIBRARY.md synced to $DOCS_MM"
fi

# 8) Web gates, same as the CI 'web-build' job (plus eslint, which CI omits).
if [ -d web/node_modules ]; then
    step "web: vitest + tsc + vite build + eslint"
    (cd web && npm test && npm run build && npm run lint)
    test -s web/dist/screenshots/full-view.png
    cmp -s docs/screenshots/full-view.png web/dist/screenshots/full-view.png
    echo "    WASM interface screenshot preserved"
    step "deploy: built frontend assets"
    python3 deploy/tk_webassets.py
else
    step "web checks SKIPPED (web/node_modules missing — CI covers them)"
fi

# 9) Biome is the repository-wide JavaScript/JSON formatter and linter.
if [ -x node_modules/.bin/biome ]; then
    step "javascript/json: Biome"
    npx --no-install biome ci .
else
    step "biome SKIPPED (run npm ci in the repository root)"
fi

# 10) Python gates. Ruff setup is lightweight; Pyright additionally needs the
#    training dependencies from training/requirements-lock.txt.
if [[ -d .venv/bin ]]; then
    PATH="$PWD/.venv/bin:$PATH"
    export PATH
fi

if command -v ruff >/dev/null 2>&1; then
    step "python: ruff check ."
    ruff check .
else
    step "ruff SKIPPED (run 'make python-setup' to install Ruff)"
fi

if command -v pyright >/dev/null 2>&1 && python3 -c 'import torch' >/dev/null 2>&1; then
    step "python: pyright"
    pyright
else
    step "pyright SKIPPED (install training/requirements-lock.txt to enable it locally)"
fi

# 11) Android 4.4–6 legacy gate: compile JNI for both supported ABIs.
step "android legacy: ARM32 + ARM64 Rust JNI compile"
rustup target add armv7-linux-androideabi aarch64-linux-android >/dev/null 2>&1
cargo check --target armv7-linux-androideabi \
    --no-default-features --features cpu,server --lib
cargo check --target aarch64-linux-android \
    --no-default-features --features cpu,server --lib

if command -v cargo-ndk >/dev/null 2>&1 \
    && { [ -n "${ANDROID_NDK_HOME:-}" ] || [ -n "${ANDROID_HOME:-}" ]; }; then
    step "android legacy: build JNI libraries + verify API-19 symbols"
    bash scripts/build-android-legacy.sh
    if command -v gradle >/dev/null 2>&1; then
        step "android legacy: assemble APK splits"
        (cd android-legacy && gradle wrapper --gradle-version 8.9 && ./gradlew assembleDebug)
        step "android legacy: Java unit tests"
        (cd android-legacy && ./gradlew testAndroid50Arm64DebugUnitTest)
    else
        echo "    APK assembly/tests SKIPPED (Gradle is not installed)"
    fi
else
    step "android legacy build SKIPPED (requires cargo-ndk and an Android NDK)"
fi

# 12) Exercise the native Tauri compilation locally when the CLI is installed.
# The workflow performs the full bundle after generating platform icons; the
# local check uses --no-bundle so it does not leave generated installers behind.
tauri_generated=0
cleanup_tauri_generated() {
    if [[ "$tauri_generated" -ne 1 ]]; then
        return
    fi

    find src-tauri/icons -maxdepth 1 -type f \
        \( -name '*.png' -o -name '*.ico' -o -name '*.icns' \) \
        -delete 2>/dev/null || true
    rm -rf -- src-tauri/icons/android src-tauri/icons/ios src-tauri/gen
}
trap cleanup_tauri_generated EXIT

if cargo tauri --version >/dev/null 2>&1; then
    step "tauri: generate icons + native compile (no bundle)"
    test -s src-tauri/icons/app-icon.svg
    tauri_generated=1
    cargo tauri icon src-tauri/icons/app-icon.svg
    cargo tauri build --no-bundle
else
    step "tauri checks SKIPPED (install cargo-tauri and Linux WebKitGTK 4.1 deps to enable them)"
fi

# 13) Validate the container definition and build it locally; this catches
# Dockerfile failures before release.yml reaches Build and publish image.
if command -v docker >/dev/null 2>&1 && docker compose version >/dev/null 2>&1; then
    step "docker compose config + image build"
    docker compose config --quiet
    docker build --file Dockerfile --tag taikyokushogi-ci:local .
else
    step "docker checks SKIPPED (Docker Compose is not installed)"
fi

printf '\nALL GREEN — safe to push.\n'
