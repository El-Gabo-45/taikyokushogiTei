#!/usr/bin/env bash
# Build the engine core as a browser-ready WebAssembly package.
# Requires: rustup target add wasm32-unknown-unknown
#           cargo install wasm-pack --locked
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if ! rustup target list --installed | grep -qx wasm32-unknown-unknown; then
  echo "wasm32 target missing — run: rustup target add wasm32-unknown-unknown" >&2
  exit 1
fi
if ! command -v wasm-pack >/dev/null 2>&1; then
  echo "wasm-pack missing — run: cargo install wasm-pack --locked" >&2
  exit 1
fi

# Native-only deps (SQLite research, zstd networks, axum server) are excluded.
echo "==> building wasm32 package into web/wasm-pkg"
wasm-pack build --target web --out-dir web/wasm-pkg --no-default-features --features wasm
echo "==> done: web/wasm-pkg/taikyokushogi.js + taikyokushogi_bg.wasm"
