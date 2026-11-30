#!/usr/bin/env bash
# Fast Rust-only verification gate: the loop used while iterating on the
# engine. It covers what CI's Rust jobs check without touching web, Python,
# Docker or the network:
#
#   1. cargo fmt --check
#   2. cargo clippy --all-targets --features server -- -D warnings
#   3. cross-clippy for aarch64 (lib, cpu-only) when the target is installed
#   4. MSRV `cargo check --all-targets --features server` (Rust 1.89)
#   5. lib + integration + doc tests
#
# `make ci-local` is still the heavier full CI mirror (USI smoke, web, Python,
# Docker). Use this one on every save; use that one before a push.
#
#   bash scripts/verify.sh          # or: make verify
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n==> %s\n' "$1"; }

target_installed() {
    rustup target list --installed 2>/dev/null | grep -qx "$1"
}

toolchain_installed() {
    rustup toolchain list 2>/dev/null | grep -q "^${1}"
}

DEFAULT_MSRV="$(sed -n 's/^rust-version *= *"\([^"]*\)".*/\1/p' Cargo.toml | head -n1)"
MSRV="${MSRV:-${DEFAULT_MSRV:-1.89}}"
AARCH64_TARGET="${AARCH64_TARGET:-aarch64-unknown-linux-gnu}"

step "cargo fmt --check"
cargo fmt --check

step "cargo clippy --all-targets --features server -- -D warnings"
cargo clippy --all-targets --features server -- -D warnings

step "cross-clippy: ${AARCH64_TARGET} (lib, --no-default-features --features cpu)"
if target_installed "$AARCH64_TARGET"; then
    cargo clippy --target "$AARCH64_TARGET" --lib --no-default-features --features cpu -- -D warnings
else
    printf '    skipped (install it with: rustup target add %s)\n' "$AARCH64_TARGET"
fi

step "MSRV ${MSRV}: cargo check --all-targets --features server"
if toolchain_installed "$MSRV"; then
    cargo "+${MSRV}" check --all-targets --features server
else
    printf '    skipped (install it with: rustup toolchain install %s)\n' "$MSRV"
fi

step "cargo test --lib"
cargo test --lib

step "cargo test --tests"
cargo test --tests

step "cargo test --doc"
cargo test --doc

printf '\nALL GREEN — Rust gates passed.\n'
