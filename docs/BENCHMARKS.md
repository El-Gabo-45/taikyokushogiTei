# Benchmarks, performance and examples

## Performance

Measured on the development machine (Intel Xeon E3-1230 V2, 4c/8t,
16 GB RAM) with the release-mode benchmarks (`cargo run --release
--example bench_nps`, `--example microbench` and `--example bench_fixed
1 2 3 4`). All search rows are **single-threaded** (`threads = 1`). These
are single-run measurements — expect roughly ±10–20 % run-to-run variance
depending on machine load (a busy sibling hyperthread can double a
component row).

Component timings come from `microbench` (median of nine passes after a
64-call warm-up) on a board built once, so they measure the operation
itself rather than board construction. `Board::initial()` alone costs
~45 µs (804 pieces, PSQT and royal lists), which is why earlier revisions
— whose component closures rebuilt the board every iteration — reported
~45–50 µs for every row. Those rows measured construction, not the
operation.

| Metric | Value |
| --- | --- |
| Legal moves from the initial position | 512 |
| Move generation (`legal_moves`, initial position) | ~26 µs/call |
| Move generation (`legal_moves`, midgame, ~730 pieces) | ~23–39 µs/call |
| Static evaluation (`evaluate`, hand-crafted) | ~0.04 µs/call |
| `apply` + `undo` round trip | ~0.21 µs/call |
| `material_score` (incremental, O(1)) | < 0.01 µs/call |
| `Board::clone` (cost per Lazy-SMP worker) | ~0.18 µs/call |
| Perft(2) | 260,917 nodes @ ~10–14 M nodes/s |
| Search — depth 1 | ~4 ms (1,535 nodes) |
| Search — depth 2 | ~82 ms (39,392 nodes, ~480 k nps) |
| Search — depth 3 | ~95–110 ms (68,911 nodes, ~640–730 k nps) |
| Search — depth 4 | ~1.25 s (623,548 nodes, ~490 k nps) |
| Search — depth 5 | ~2.0 s (734,448 nodes, ~360 k nps) |
| Search — depth 6 | ≥ 30 s (11–12 M nodes at ~370–385 k nps — hits the 30 s benchmark budget) |

On the current AVX-capable development CPU, the forced NNUE comparison
(`make bench-nnue BENCH_RUNS=3 SIMD_FORCE=...`) measured approximately:

| Forced backend | Incremental evaluate | Full refresh |
| --- | ---: | ---: |
| scalar | 0.903 µs/call | 116.817 µs/call |
| SSE2 | 0.921 µs/call | 113.039 µs/call |
| SSE4.1 | 0.711 µs/call | 114.713 µs/call |

These are short local medians and include normal scheduler noise. The result
shows that the optimization is not limited to SSE4.1: SSE2 has its own
feature-update and bitboard kernels, while SSE4.1 adds cheaper sign extension.
On CPUs without SSE4.1, dispatch now selects SSE2 instead of scalar.

### What made these numbers

The component rows include the recent SIMD and movegen work:

* Runtime-dispatched AVX-512/AVX2/AVX NNUE and occupancy `and`/`and_new`,
  plus `vpopcntq`/POPCNT popcounts (details in [NNUE.md](NNUE.md)).
* Runtime-dispatched SSE4.1 NNUE feature updates and occupancy intersections;
  the SSE4.1 kernels are parity-tested against the scalar path and are selected
  when AVX is unavailable.
* A fused `and_new` that writes its result directly, and a cached King
  piece id, so `evaluate` no longer hashes `"K"` twice per node; the
  hand-crafted evaluation fell from ~0.10 µs to ~0.04 µs.
* Move generation no longer runs the special-piece fallback for the ~90 %
  of pieces served by the flat attack templates. That fallback only
  re-emitted the same destinations, which the per-piece dedup pass then
  removed; skipping it cut initial-position move generation ~36 %
  (≈40 µs → ≈26 µs) and raised perft(2) NPS ~40 %.

Reproduce with:

```bash
make check                 # fast Rust gate (fmt, clippy x2, MSRV, tests)
cargo run --release --example check_movecounts   # -> 512 legal moves
./target/release/taikyokushogi-cli perft 2       # -> 260917
cargo run --release --example bench_fixed 1 2 3 4
make bench-stat            # median/min/max of the chosen example (default microbench)
make bench-api BENCH_RUNS=9 API_BENCH_ITERS=20  # in-process API + depth-1 search
make bench-scalar BENCH_RUNS=9                 # forced scalar baseline
make bench-sse2 BENCH_RUNS=9                   # forced SSE2 baseline
make bench-sse3 BENCH_RUNS=9                   # forced SSE3 tier
make bench-sse41 BENCH_RUNS=9                  # forced SSE4.1 path
make bench-sse BENCH_RUNS=9                    # x86-64-v2/SSE build profile
make bench-avx BENCH_RUNS=9                    # x86-64-v2 + AVX build profile
make bench-avx2 BENCH_RUNS=9                   # skips safely without AVX2
make bench-native BENCH_RUNS=9                 # host-tuned build profile
scripts/bench_simd_matrix.py --runs 9          # all portable/SIMD profiles
make bench-ab A=/tmp/before B=/tmp/after   # A/B two binaries, per-metric delta
make contract             # `bestmove <mv> [mid <sq>] score <s> nodes <n> time <t>ms` check
cargo run --release --example bench_nps          # full component + NPS report
```

Every depth from 1 upward runs a real alpha-beta search: the old depth≤3
material-delta shortcut (which made shallow depths equivalent to depth 1)
was **removed outright** rather than left as a switch — see the historical
note in `src/search/root.rs`.

The search (`src/search/`) uses iterative deepening with aspiration
windows, principal-variation search (PVS), a transposition table with
lock-free concurrent access, killer / counter / history move ordering,
late move reductions, null-move pruning, razoring / reverse-futility /
futility / static-eval pruning, internal iterative deepening, staged move
generation and quiescence search.

**Lazy SMP is opt-in, not automatic.** The default is one worker
(`search::DEFAULT_THREADS = 1`), which is also what every number above
measures. Workers are requested per call — CLI `--threads N` /
`setoption threads N` / `go threads N`, the per-side `threadsA` /
`threadsB` keywords of `selfplay` / `match` / `sprt`, or
`Board::search_threads(depth, ms, threads)` / `search::search_threads` from
the library. Up to `search::MAX_THREADS = 64` workers share one lock-free
transposition table; each worker rotates the root move ordering by its
index, and the master adopts a worker's result when that worker completed
a deeper iteration than the master did. Results with `threads > 1` are
**not bit-reproducible**.

## Strength testing

Strength changes are measured with the built-in `elo` module — see
[ELO measurement](CLI.md#elo-measurement) for the `match` / `sprt` commands, and
`cargo run --release --example match_race -- 20 3 2 5000 4` for the
head-to-head example (depth 3 vs depth 2, 20 games).

The latest recorded absolute-strength report (self-referential Elo depth
ladder, anchored at depth 1 = 0) lives in **[STRENGTH.md](STRENGTH.md)**.
It is a dated measurement, not automatically refreshed by builds; run
`make strength` to measure the current checkout and replace it.

Head-to-head matches between any two search configurations (depths, time
budgets, handcrafted vs NNUE via the eval toggle) with alternating colors
and deterministic opening randomization. For publishable Elo claims, run
>= 1000 games and compute a confidence interval or SPRT bounds on the
W/L/D counts.

## Comparing engine versions

`match_race` can only compare configurations of the *same* binary. To
measure a code change itself, race two engine executables with
`version_race` (the harness orchestrates both processes with
`position`/`go`; it never searches):

```bash
# current build vs the previous commit (builds the old ref in a worktree)
make version-race
make version-race OLD=HEAD~5

# with NNUE on both sides and an SPRT stop rule
make version-race OLD=HEAD~3 RACE_NET=nets/experimental-v1.tkn.zst RACE_ARGS="sprt=0:50"

# or point the harness at any two binaries yourself
cargo run --release --example version_race -- 40 2 2000 6 \
  engineA=target/release/taikyokushogi-cli engineB=/path/to/old/taikyokushogi-cli
```

The Makefile target builds `OLD` in a throwaway git worktree under
`target/version-race/` (removed afterwards), so both sides are genuine
binaries of the two versions. Side A plays Black on even games; results
are deterministic for a given invocation (seeded openings).

## Examples and Benchmarks

All examples run with `cargo run --release --example <name>`:

| Example | Purpose |
| --- | --- |
| `bench_fixed` | Deterministic fixed-depth search benchmark (depths as args) |
| `bench_nps` | NPS + component timing (movegen, eval, apply/undo) + bottleneck analysis |
| `microbench` | Low-noise timing of one operation on a prebuilt board (median of nine passes, warm-up; excludes board construction) |
| `check_movecounts` | Legal move count from the initial position |
| `stress_undo` | Apply/undo stress test (checks the board state round-trips) |
| `bench`, `bench_deep`, `bench_depth1`, `bench_midgame`, `bench_thorough`, `bench_time` | Additional benchmarks |
| `export_piece_metadata` | Writes `training/piece_metadata.json` for the NNUE pipeline |
| `toggle_nnue` | Attach/detach an NNUE network on a board (smoke test) |
| `play` | Minimal command-line game loop |
| `check_db` | Self-play SQLite database sanity checks |
| `match_race` | Head-to-head Elo/SPRT matches between two configs |
| `elo_report` | Stockfish-style **Elo depth ladder**: measures the engine's current strength and writes the markdown/JSON report (refreshes `docs/STRENGTH.md`) |
| `perft`, `perft_breakdown` | Perft counts / perft(1) breakdown by piece type |
| `oracle_walk` | Random-walk invariant oracle (apply/undo round-trip checks) |
| `nnue_speed` | NNUE incremental `evaluate()` vs full refresh speed |
| `server_bench` | In-process `/api/health`, `/api/debug` and `/api/search` latency |
| `depth_quick`, `depth_time` | Midgame depth sweep with a 2 s budget / untimed depths 1–5 from the start position |

Examples that take arguments: `bench_fixed <depths...>`, `perft [depth]`,
`match_race [games] [depthA] [depthB] [time_ms] [opening_plies]
[netA=PATH|netB=PATH|sprt=elo0:elo1]`; the rest run as-is.

```bash
cargo run --release --example bench_fixed 4 5 6   # fixed-depth search at depths 4, 5, 6
cargo run --release --example check_movecounts    # -> 512 legal moves
cargo run --release --example bench_nps           # full benchmark report
RUSTFLAGS='-C target-cpu=x86-64-v2' cargo run --release --example microbench
RUSTFLAGS='-C target-cpu=x86-64-v2 -C target-feature=+avx' cargo run --release --example microbench
RUSTFLAGS='-C target-cpu=x86-64-v2' cargo run --release --example server_bench -- 20
```

`bench-scalar`, `bench-sse2` and `bench-sse41` set `SIMD_FORCE` only for
diagnostic comparison. With no override, runtime dispatch selects the widest
supported backend. `bench-avx2` and `bench-avx512` skip safely when the host
does not expose the required instruction set.

See [../examples/README.md](../examples/README.md) for more details on
examples and flags.
