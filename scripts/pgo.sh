#!/usr/bin/env bash
# Profile-guided optimization (PGO) release build.
#
# A release build is instrumented, a representative search workload is run to
# collect edge/block profiles, the profiles are merged with `llvm-profdata`,
# and the engine is rebuilt with `-Cprofile-use`. LLVM then lays out the hot
# search/movegen/eval paths for the real branch distribution instead of a
# generic one.
#
# Usage:
#   scripts/pgo.sh                       # depths 4 and 5, target/pgo
#   PGO_DIR=/tmp/pgo scripts/pgo.sh
#   PGO_BENCH_ARGS="3 4" scripts/pgo.sh  # shallower, faster profile run
#   PGO_NET=/path/to/network.tkn scripts/pgo.sh
#
# A net-attached search is part of the profile. Without it LLVM treats the
# NNUE kernels as cold and the resulting binary is *slower* in real play
# (measured +12.6 % instructions on a depth-4 search). PGO_NET selects the
# network; when unset, the published name is picked up if present and
# loadable, otherwise the NNUE run is skipped with a warning.
#
# The final binaries live in target/release (the instrumented ones are
# overwritten). PGO changes performance only, never search behaviour: the
# bench golden hash must be identical before and after.
#
# Requires the `llvm-tools-preview` rustup component:
#   rustup component add llvm-tools-preview
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT"

CARGO=${CARGO:-cargo}
PGO_DIR=${PGO_DIR:-target/pgo}
# `-Cprofile-use` is resolved relative to rustc's working directory, which is
# not guaranteed to be the crate root while Cargo builds dependencies. Always
# hand the compiler an absolute path.
if [[ "$PGO_DIR" != /* ]]; then
    PGO_DIR="$ROOT/$PGO_DIR"
fi
PROFILE_DIR="$PGO_DIR/raw"
MERGED="$PGO_DIR/merged.profdata"
# Depth(s) passed to bench_fixed. Depth 4 exercises the full pruning/ordering
# stack; depth 5 adds a deeper, narrower tree. Keep this bounded: the
# instrumented binary is ~2-3x slower and every run writes profile data.
PGO_BENCH_ARGS=${PGO_BENCH_ARGS:-"4 5"}

# Network used for the NNUE part of the profile (see the header).
PGO_NET=${PGO_NET:-}
if [[ -z "$PGO_NET" ]]; then
    for candidate in nets/experimental-v1.tkn nets/experimental-v1.tkn.zst; do
        if [[ -f "$candidate" ]]; then
            PGO_NET=$candidate
            break
        fi
    done
fi

# Rust ships llvm-profdata with llvm-tools-preview inside the sysroot.
find_profdata() {
    if [[ -n "${LLVM_PROFDATA:-}" ]]; then
        printf '%s\n' "$LLVM_PROFDATA"
        return
    fi
    local candidate
    candidate="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/llvm-profdata"
    if [[ -x "$candidate" ]]; then
        printf '%s\n' "$candidate"
        return
    fi
    # Fallback for distributions that install LLVM tools elsewhere.
    command -v llvm-profdata 2>/dev/null || true
}

PROFDATA=$(find_profdata)
if [[ -z "$PROFDATA" || ! -x "$PROFDATA" ]]; then
    cat >&2 <<'EOF'
error: llvm-profdata not found.
Install the Rust LLVM tools with:
    rustup component add llvm-tools-preview
or point LLVM_PROFDATA at an existing llvm-profdata binary.
EOF
    exit 1
fi

echo "==> PGO directory: $PGO_DIR"
rm -rf "$PGO_DIR"
mkdir -p "$PROFILE_DIR"

BINS=(--bin taikyokushogi-cli --bin taikyokushogi-usi --bin taikyokushogi-atsi --bin nnue)
EXAMPLES=(--example bench_fixed --example microbench)

echo "==> 1/4 building instrumented binaries"
RUSTFLAGS="-Cprofile-generate=$PROFILE_DIR ${RUSTFLAGS:-}" \
    "$CARGO" build --release "${BINS[@]}" "${EXAMPLES[@]}"

echo "==> 2/4 collecting profiles (bench_fixed $PGO_BENCH_ARGS)"
# bench_fixed drives movegen, eval, TT, PVS and quiescence deterministically.
# shellcheck disable=SC2086
target/release/examples/bench_fixed $PGO_BENCH_ARGS >/dev/null
# microbench covers the standalone component hot paths (apply/undo, move lists).
target/release/examples/microbench >/dev/null

if [[ -n "$PGO_NET" && -f "$PGO_NET" ]]; then
    echo "==> profiling NNUE workload ($PGO_NET, depth 4)"
    # A network from a different architecture is rejected at load time; probe
    # first so a stale nets/ file cannot abort the whole PGO build.
    if target/release/taikyokushogi-cli --net "$PGO_NET" --depth 1 --go >/dev/null 2>&1; then
        target/release/taikyokushogi-cli --net "$PGO_NET" --depth 4 --go >/dev/null
    else
        echo "warning: $PGO_NET cannot be loaded by this build; skipping the" >&2
        echo "         NNUE profile. Pass PGO_NET=<compatible.tkn> to include it." >&2
    fi
else
    echo "warning: no NNUE network found; the PGO build will be slower with a" >&2
    echo "         network attached. Set PGO_NET=<file.tkn|.tkn.zst> to include it." >&2
fi

shopt -s nullglob
profraws=("$PROFILE_DIR"/*.profraw)
if (( ${#profraws[@]} == 0 )); then
    echo "error: no .profraw files were produced in $PROFILE_DIR" >&2
    exit 1
fi

echo "==> 3/4 merging ${#profraws[@]} profile(s)"
"$PROFDATA" merge -o "$MERGED" "${profraws[@]}"

echo "==> 4/4 rebuilding with profile data"
RUSTFLAGS="-Cprofile-use=$MERGED ${RUSTFLAGS:-}" \
    "$CARGO" build --release "${BINS[@]}" "${EXAMPLES[@]}"

echo "==> PGO build complete: $MERGED"
echo "    Verify behaviour is unchanged: target/release/taikyokushogi-cli bench search 2"
