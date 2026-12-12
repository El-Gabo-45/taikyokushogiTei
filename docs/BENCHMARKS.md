# Benchmarks, performance and examples

## Performance

Measured on the development machine (Intel Xeon E3-1230 V2, 4c/8t,
16 GB RAM) with the release-mode benchmarks (`cargo run --release
--example microbench` and `--example bench_fixed <depth>`). All search rows
are **single-threaded** (`threads = 1`); the
[multi-core scaling](#multi-core-scaling-lazy-smp) subsection is the
deliberate exception.

Every figure is a median, not a single sample. Component rows are the median
of five `microbench` invocations, and each invocation is itself the median of
nine passes after a 64-call warm-up on a board built once, so a row measures
the operation rather than board construction. Search rows are the median of
three fresh processes per depth — a fresh process per depth matters, because
`bench_fixed 1 2 3 4` reuses the transposition table across depths and
therefore reports different (smaller) node counts.

`Board::initial()` alone costs ~45 µs (804 pieces, PSQT and royal lists),
which is why earlier revisions — whose component closures rebuilt the board
every iteration — reported ~45–50 µs for every row. Those rows measured
construction, not the operation.

| Metric | Value |
| --- | --- |
| Legal moves from the initial position | 512 |
| Move generation (`legal_moves`, initial position) | ~17 µs/call |
| Move generation (`legal_moves`, midgame, 470 moves after 12 plies) | ~15.3 µs/call |
| Static evaluation (`evaluate`, hand-crafted) | ~0.05 µs/call |
| `apply` + `undo` round trip | ~0.06 µs/call |
| `material_score` (incremental, O(1)) | < 0.01 µs/call |
| `Board::clone` (cost per Lazy-SMP worker) | ~0.20 µs/call |
| Perft(2) | 261,150 nodes, ~25 ms (~10.4 M nodes/s) |
| Search — depth 1 | ~34 ms (1,535 nodes; process start-up dominates) |
| Search — depth 2 | ~149 ms (102,673 nodes, ~690 k nps) |
| Search — depth 3 | ~152 ms (105,933 nodes, ~695 k nps) |
| Search — depth 4 | ~3.06 s (2,595,247 nodes, ~848 k nps) |
| Search — depth 5 | ~3.01 s (2,598,785 nodes, ~862 k nps) |
| Search — depth 6 | ~22.4 s (13,530,747 nodes, ~605 k nps) |

The search node counts are fixed by the position and the search tree, so they
are reproducible even when the timings are not: only depth 1 is dominated by
process start-up (about 30 ms of its 34 ms). Across the three runs the spread
was 3.03–3.08 s at depth 4 and 22.35–22.46 s at depth 6, which is why the
values are rounded to the digits that are stable.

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

### How these numbers are measured

Two different metrics appear in this document, and they are not
interchangeable:

* **Retired instructions** (`perf stat -e instructions` on the deterministic
  `bench_fixed` workload) is the metric used to decide whether a change is
  kept. Inside one `perf stat -r N` invocation the estimate is stable to
  ~±0.05 %, but the same binary can drift by up to ~0.5 % between sessions
  with host load. Builds are therefore preserved and compared **alternated in
  one loop**, and a change is judged by the median of the paired ratios, not
  by two absolute means; an interleaved delta below ~0.2 % is treated as
  noise.
* **Wall time / cycles** is what the table above reports, but on a shared host
  cycle counts vary by several percent between runs (scheduler and sibling
  hyperthread effects). A change is only called a cycle win when every paired
  sample moves in the same direction; otherwise the instruction count decides.

Attribution comes from flat `perf record --sort symbol` (the symbol-level
split is reliable; call-graph/line attribution through inlined frames was not)
and from `callgrind` instruction counts for line-level work.

Every change must keep the golden hashes identical, so the A/B pair is
searching a byte-identical tree. The hashes come from the four-position CLI
benchmark; the instruction counts come from the single initial position:

```bash
# deciding metric: 4–5 runs per binary, mean and spread from perf
CARGO_PROFILE_RELEASE_DEBUG=1 CARGO_PROFILE_RELEASE_STRIP=none \
  cargo build --release --example bench_fixed
perf stat -e instructions -r 5 -- ./target/release/examples/bench_fixed 4

# golden hashes (tree must be identical)
./target/release/taikyokushogi-cli bench search 2   # 24b58e14e217469b
./target/release/taikyokushogi-cli bench search 4   # 8d1947fbbbfbe6e2
```

`bench_fixed 4` searches 2,595,247 nodes from the initial position; the
four-position CLI benchmark searches 2,617,202 nodes at depth 4. The
instruction deltas quoted below are means of 4–5 `perf stat` runs of
`bench_fixed 4`, or interleaved paired ratios where explicitly stated; ±
figures, where quoted, are the spreads `perf stat -r` reports for that pair.

Both benches run with the **hand-crafted evaluator**: `bench_fixed` and
`bench search` build their own boards and never attach a network, so the
golden hashes do not exercise the NNUE kernels. NNUE costs are measured
separately, with an explicit `--net` search.

### What made these numbers

The component rows include the recent SIMD and movegen work:

* Runtime-dispatched AVX-512/AVX2/AVX NNUE and occupancy `and`/`and_new`,
  plus `vpopcntq`/POPCNT popcounts (details in [NNUE.md](NNUE.md)).
* Runtime-dispatched SSE4.1 NNUE feature updates and occupancy intersections;
  the SSE4.1 kernels are parity-tested against the scalar path and are selected
  when AVX is unavailable.
* A fused `and_new` that writes its result directly, and a cached King
  piece id, so `evaluate` no longer hashes `"K"` twice per node; the
  hand-crafted evaluation fell from ~0.10 µs to ~0.04–0.05 µs.
* Move generation no longer runs the special-piece fallback for the ~90 %
  of pieces served by the flat attack templates. That fallback only
  re-emitted the same destinations, which the per-piece dedup pass then
  removed; skipping it cut initial-position move generation ~36 % at the
  time (≈40 µs → ≈26 µs) and raised perft(2) NPS ~40 %. Later template work
  brought the current measured cost to ~17 µs.
* Flat attack templates resolve jump landings from a 10 KB per-square
  validity bitmask (`JUMP_VALID`) plus a single 49-entry signed-offset table
  (`JUMP_DELTA`), instead of a 127 KB table of absolute destinations. Two
  L1-resident loads (an 8-byte mask per square, a 1-byte delta per jump)
  replace one 2-byte load from a table that could not stay cached across the
  piece list: −0.23 % instructions (21.314 → 21.265 B, n = 5).
  An intermediate 63 KB per-`(square, delta)` `i8` offset table was
  instruction-neutral (+0.05 %) and left more cache pressure, so the mask
  replaced it. The promotion-zone / farthest-rank tables are compile-time
  `const` arrays instead of `OnceLock`s, removing an atomic load from every
  emitted move.
* The three ray walkers no longer build a checked `&ray[..limit]` subslice:
  the `(start, len)` invariant of `RayTable::new` is asserted in debug and the
  slice is taken unchecked. Move order and contents are unchanged: −1.46 %
  instructions (20.979 → 20.673 B, n = 5).
* Each flat template now carries its `(dr, dc)` jump offsets next to the
  delta codes, so `jump_dest` no longer reloads the 49-byte `JUMP_DELTA`
  table: −0.63 % instructions (20.673 → 20.542 B, n = 5); the template grows
  32 B (+32 KiB for the 1,024 templates). An interleaved A/B of the preserved
  binaries confirms the pair at −2.1 % (21.108 → 20.655 B, 3 pairs), with
  both golden hashes unchanged.
* The range-capture generator takes its stage (all / captures / quiets) as a
  const generic parameter instead of a runtime enum, and the forced-promotion
  test checks the per-piece constant before loading the farthest-rank table.
  The sweep revisits ~200 squares per call, so the per-square mode dispatch
  was pure overhead: −1.26 % instructions (21.379 → 21.109 B, n = 4, spread
  ±0.02 %). The table above was measured with this change in place.
* The per-piece sort-and-dedup pass is skipped for the 91 % of templates whose
  atoms are provably disjoint.
* The capture and quiet stages of the search are a true partition: special
  pieces now contribute their ordinary slide/jump captures (previously
  dropped), and non-capturing promotions are generated by exactly one stage.
  A 40-ply walk asserts coverage *and* disjointness.
* Capture ordering keeps only the beam prefix (one linear partition + a small
  sort), the quiet stage sorts the retained LMP prefix, and the capture loop
  no longer computes an unused counter-move key per move.
* The capture stage sorts packed `u64` keys — score in the high 32 bits,
  buffer index in the low 32 — and compares only the high half, removing a
  second dependent load per comparison. pdqsort's decisions depend only on
  comparison outcomes, so the tie permutation, the searched-move order and
  the golden hashes are unchanged: −1.34 % instructions (22.141 → 21.844 B,
  n = 5).
* Move ordering is split by stage: `score_tactical` serves the capture loop
  (every move there is tactical by construction) and `score_quiet` serves the
  quiet loop (only promotions are tactical), so the classification test
  leaves both hot loops. `score_move` remains for the root's mixed list and
  the tests: −2.53 % instructions (21.846 → 21.293 B, n = 5).
* The repetition-count map uses an identity hasher over Zobrist keys and
  caches the hot count in the board, replacing the per-node walk of a
  repetition-history `Vec`; the controlled microbench now measures the whole
  `apply`+`undo` pair at ~0.06 µs/call.

### End-to-end effect of this round

Instruction counts are the gating metric, but the user-visible effect is
throughput. The canonical absolute figures are the table above; this section
compares builds *within one session*, because absolute times drift by a
few percent between sessions on this host. Five rounds were run back to back,
each cycling through the old build and the current tree, so scheduler drift
hits both equally:

| Build | Median time | Median NPS | Instructions |
| --- | ---: | ---: | ---: |
| before the round (pre capture-key sort) | 3,190.3 ms | 813,474 | 22.14 B |
| current | 2,943.2 ms | 881,792 | 21.109 B |
| current / old | 0.923 (−7.7 %) | 1.084 (+8.4 %) | 0.954 (−4.66 %) |

The direction was consistent: the current build was faster in all five
interleaved rounds, and the observed time ranges do not overlap
(2,891–3,029 ms versus 3,125–3,299 ms). The current build's median here is
3.9 % below its standalone median in the table above (3,062 ms) — that is the
session-to-session drift the interleaving cancels, so the ratio, not the
absolute value, is the result. NPS still varies several percent between runs,
so the percentages confirm the instruction deltas rather than being an
independent measurement.

The last change alone (const-generic `RangeMode`) is throughput-neutral: it
removes 1.26 % of instructions, but its time samples sit inside the run-to-run
spread (median 2,943 ms versus 2,917 ms for the previous build, with the two
builds trading places across the five rounds). That matches its cycle samples,
which were also flat.

### Build-level round: bounds checks, jump deltas and PGO

Two movegen changes and the build-level measurements from the 2026-12-11
round (command lines, hashes and the full diagnostics are in
[PERF_PLAN.md](PERF_PLAN.md)). All rows are interleaved A/Bs of preserved
binaries, so host drift cancels:

| Pair | Instructions | Δ | Time |
| --- | ---: | ---: | ---: |
| baseline → unchecked ray subslices + template jump deltas | 21.108 → 20.655 B | −2.1 % | flat |
| same tree → PGO (bench-only profile) | 20.655 → 19.268 B | −6.7 % | −6.2 % |
| same tree → PGO (bench + NNUE profile), classical bench | — | ≈ −6.1 % vs no PGO | — |
| NNUE depth-4 search, no PGO → bench+NNUE PGO | 69.63 → 67.35 B | −3.3 % | −4.2 % (cycles) |

Both golden hashes are unchanged in all four builds. The NNUE comparison is
why the PGO profile now includes a network run: a bench-only profile makes
the NNUE path *slower* (+12.6 % instructions, 78.38 B), because LLVM sees the
network kernels as cold. The NNUE row is measured with
`taikyokushogi-cli --net nets/tk-1m.tkn --depth 4 --go` (2,639,314 nodes,
`e34f33`, identical in every build).

### Hot-path round: unchecked accessors, path repetition and TT early exit

The 2026-12-12 round (details in §5 of
[PERF_PLAN.md](PERF_PLAN.md)). Same protocol: preserved binaries, interleaved
pairs, median paired ratio, both golden hashes re-checked on every build.

| Step | Instructions | Δ |
| --- | ---: | ---: |
| §1 build (ray walk + jump deltas) | 20.663 B | — |
| path-scan repetition instead of a hash-map probe per apply/undo | 20.524 B | −0.70 % |
| drop dead compact-list skips in the generators | 20.230 B | −1.44 % |
| unchecked template lookup | 20.055 B | −0.86 % |
| unchecked cell reads in the generators | 19.578 B | −2.42 % |
| piece list iterated as a slice | 19.528 B | −0.21 % |
| TT probe stops at the bucket's first empty slot | 19.482 B | −0.25 % |
| unchecked piece-list add/remove | 19.317 B | −0.84 % |
| **cumulative (median of 5 pairs)** | **19.310 B** | **−6.5 %** |

`perft(2) = 261150`, `perft(3) = 143266370`, `stress_undo` reports
`mismatches=0`, and the release test suite passes. Time stayed inside the
run-to-run spread, so the table is an instruction result only.

### Measured and rejected

Negative results are kept on the record so they are not retried blind. All
figures are `bench_fixed 4` instruction counts unless stated otherwise.

* **PSQT decomposition into family/rank tables.** Replacing the 5.3 MB
  `(piece type × square × color)` tensor with `family_value_fast` plus a
  `(family, rank, color)` zone table removed the random lookups but added
  more ALU work than the cache misses cost: +7.5 % instructions and +8.5 %
  cycles (21.274 → 22.874 B / 10.91 → 11.83 B, n = 5).
* **PSQT as a fixed-length boxed array / index mask.** Giving the piece-type
  dimension a compile-time length so the bounds check disappears was neutral
  (21.095 B versus 21.10 B before, n = 4–5); replacing the `min(511)` clamp
  with a mask on top of it was worse (+0.56 %, 21.225 B, n = 4).
* **Transposition-table software prefetch.** Prefetching the probe's slot
  ahead of the probe measured neutral to worse on both metrics: the probe is
  latency-bound rather than miss-bound, and the prefetch only competed for
  issue slots.
* **Packing the quiet-stage `(score, move, index)` triples into 8 bytes.**
  The narrower entries measured slower than the 16-byte tuples, so the tuple
  layout stayed.
* **Per-slide `u64` masks to drop jump-vs-slide duplicate landings.**
  +0.6 % instructions; the existing per-piece dedup pass is cheaper.
* **Static dedup of jump codes at template-build time.** Neutral to slightly
  worse, so the runtime dedup pass was left alone.
* **Per-line occupancy bitmasks.** In both the initial and a 12-ply position
  more than 90 % of slider rays are blocked on their first square, so
  maintaining four line masks per apply/undo would cost more than the scans
  it replaces.
* **Unchecked cell access inside `apply_move` / `undo_move`.** Removing the
  bounds checks with `get_unchecked` there measured **+0.9 %** instructions
  (19.572 → 19.748 B, n = 7); LLVM already handles the loop-carried indices,
  and the unsafe accessors only constrain aliasing. Reverted.
* **Unchecked range-capture destination read/write** measured +0.15 %, and
  **unchecked royal-list/occupancy arrays** in apply/undo +0.65 % (an
  occupancy-only variant was neutral at +0.02 %). Reverted.
* **Hoisting the `JUMP_VALID` mask load** out of the jump-atom loop and
  computing destinations inline was neutral to slightly worse (+0.04 %), so
  `jump_dest` keeps its current shape.

Reproduce with:

```bash
make check                 # fast Rust gate (fmt, clippy x2, MSRV, tests)
cargo run --release --example check_movecounts   # -> 512 legal moves
./target/release/taikyokushogi-cli perft 2       # -> 261150
./target/release/taikyokushogi-cli bench search 2 # golden hash 24b58e14e217469b
./target/release/taikyokushogi-cli bench search 4 # golden hash 8d1947fbbbfbe6e2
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

### Profile-guided optimization (PGO)

`make pgo` produces a profile-guided release build. It instruments the engine,
runs `bench_fixed` (depths 4 and 5), the component microbenchmark and—when a
network is available—a net-attached depth-4 search, merges the LLVM profiles,
and rebuilds with `-Cprofile-use`. The result is a normal `target/release`
binary with the hot movegen/search/eval branches laid out for the real
workload; search behaviour—and therefore the bench golden hash—is unchanged.

```bash
rustup component add llvm-tools-preview
make pgo                                  # PGO_DIR=target/pgo, PGO_BENCH_ARGS="4 5"
make pgo PGO_NET=/path/to/network.tkn     # explicit network for the NNUE samples
make pgo PGO_BENCH_ARGS="3 4" PGO_DIR=/tmp/pgo
scripts/pgo.sh                            # same, without make
```

The network run is not optional in spirit: a profile collected only from the
classical bench marks the NNUE kernels as cold, and the resulting binary is
**slower** in real play. Measured on 2026-12-11, the bench-only profile cost
+12.6 % instructions on the depth-4 NNUE search (78.38 B versus 69.63 B for
the same tree without PGO), while a profile that also includes one
net-attached search cut it to 67.35 B (−3.3 %) and cost only +0.7 % on the
classical bench relative to the bench-only profile. `scripts/pgo.sh` uses
`PGO_NET`, else `nets/experimental-v1.tkn[.zst]`, and probe-loads the file
before profiling: a network that fails the engine's architecture check, or a
missing file, produces a warning and a classical-only profile instead of
aborting the build.

On the classical bench, PGO cut `bench_fixed 4` from 20.655 B to 19.268 B
instructions (−6.7 %, five interleaved pairs, all lower), cycles by 6.4 % and
depth-4 time by 6.2 % (seven interleaved pairs, all faster), with both golden
hashes identical. PGO is opt-in: the instrumented build takes 2–3 minutes, is
not bit-reproducible, and the portable and SIMD build profiles above remain
the shipped defaults. Compare component timings with
`make bench-ab A=/tmp/plain-microbench
B=target/release/examples/microbench BENCH_CPU=2`, or run `bench_fixed` from
both builds and compare its `time=` fields.

The BOLT check on top of PGO (viable, but instruction-neutral over PGO,
so not shipped), the counter/TT/buffer diagnostics and the ranked next steps
are in [PERF_PLAN.md](PERF_PLAN.md).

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

### Multi-core scaling (Lazy SMP)

Measured on 2026-12-12 on the same host as the single-thread numbers (Intel
Xeon E3-1230 V2: 4 cores, 8 logical CPUs with SMT siblings 0/4, 1/5, 2/6,
3/7, 3.3 GHz nominal; shared desktop, load average ~3.8). Every run is a
fresh process, pinned with `taskset -c 0-7`, `production` config. Two
protocols are reported: **fixed depth with no time limit** (the first four
tables) and a **fixed 5 s budget** (the last table). The CLI chooses an
adaptive default transposition-table size from free memory (128–256 MiB on
this host); the fixed-time table pins `--hash 128` explicitly. Five rounds
were run per setting with the thread order rotated each round; the tables
give the median, with the min–max across the five samples in parentheses.
`CPU-s` is `user + sys` from `/usr/bin/time`, `M NPS` is aggregate
`nodes / wall`, and efficiency is `speedup / threads`. The deterministic
`bench search` gate stays single-threaded; these runs are throughput
measurements, not hashes.

**Start position, hand-crafted eval, depth 4** (2,595,247 nodes at 1 thread):

| Threads | Wall ms (min–max) | Nodes | M NPS | Speedup | Efficiency | CPU-s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 2,919 (2,823–3,096) | 2,595,247 | 0.889 | 1.000 | 100 % | 2.93 |
| 2 | 2,589 (2,524–2,611) | 4,634,069 | 1.790 | 1.127 | 56.4 % | 5.17 |
| 4 | 2,267 (2,162–2,276) | 8,006,066 | 3.532 | 1.288 | 32.2 % | 9.03 |
| 8 | 2,193 (2,172–2,362) | 8,444,048 | 3.850 | 1.331 | 16.6 % | 16.05 |

**Start position, hand-crafted eval, depth 6** (13,901,476 nodes at 1 thread):

| Threads | Wall ms (min–max) | Nodes | M NPS | Speedup | Efficiency | CPU-s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 22,243 (21,694–23,184) | 13,901,476 | 0.625 | 1.000 | 100 % | 22.24 |
| 2 | 28,125 (26,707–29,285) | 30,648,635 | 1.090 | 0.791 | 39.5 % | 52.45 |
| 4 | 21,956 (20,242–22,923) | 57,694,114 | 2.628 | 1.013 | 25.3 % | 83.05 |
| 8 | 18,755 (17,247–20,770) | 59,227,401 | 3.158 | 1.186 | 14.8 % | 118.43 |

**Midgame position 2 from [`src/bench_data.rs`](../src/bench_data.rs)**
(24-ply random walk, Black to move), hand-crafted eval, depth 7
(3,312,832 nodes at 1 thread):

| Threads | Wall ms (min–max) | Nodes | M NPS | Speedup | Efficiency | CPU-s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 6,854 (6,683–7,443) | 3,312,832 | 0.483 | 1.000 | 100 % | 6.86 |
| 2 | 5,725 (5,532–6,516) | 5,507,707 | 0.962 | 1.197 | 59.9 % | 11.46 |
| 4 | 7,112 (4,999–7,673) | 13,334,061 | 1.875 | 0.964 | 24.1 % | 28.35 |
| 8 | 9,515 (8,174–12,178) | 21,274,002 | 2.236 | 0.720 | 9.0 % | 67.31 |

**Start position, NNUE (`nets/tk-1m.tkn`), depth 4** (2,639,314 nodes at
1 thread):

| Threads | Wall ms (min–max) | Nodes | M NPS | Speedup | Efficiency | CPU-s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 10,524 (10,522–10,637) | 2,639,314 | 0.251 | 1.000 | 100 % | 10.60 |
| 2 | 9,691 (9,557–9,774) | 4,818,237 | 0.497 | 1.086 | 54.3 % | 19.41 |
| 4 | 8,810 (8,747–8,955) | 8,651,495 | 0.982 | 1.195 | 29.9 % | 35.23 |
| 8 | 13,372 (13,254–13,538) | 14,896,322 | 1.114 | 0.787 | 9.8 % | 95.80 |

**Start position, hand-crafted eval, fixed 5,000 ms budget, 128 MiB TT**
(no depth limit; nodes are the total work completed in the budget):

| Threads | Wall ms | Nodes | M NPS | Node speedup | Efficiency | CPU-s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 4,999 | 4,589,448 | 0.918 | 1.00× | 100 % | 5.00 |
| 2 | 4,999 | 8,671,308 | 1.735 | 1.89× | 94.5 % | 9.99 |
| 4 | 4,999 | 15,926,844 | 3.186 | 3.47× | 86.8 % | 19.94 |
| 8 | 4,999 | 18,554,246 | 3.712 | 4.04× | 50.5 % | 36.61 |

These figures use the corrected time-management path: an expired wall-clock
deadline now publishes the cooperative stop flag, so the per-move loops
unwind immediately. Before that fix the same 5 s command could overshoot by
1–4 s on this 36×36 board (the extra nodes inflated the one-worker sample);
every run above stopped at 4,999–5,000 ms.

A `debug search 8` trace (one sample per thread count, so treat it as
indicative) shows how the gains move with depth: eight workers finished
depth 4 in 2.3 s versus 3.1 s and depth 7 in 31 s versus 53 s (a worker had
already filled the depth-7 tree while the master was still at depth 6). In
that same trace the depth-6 iteration was *slower* (28.8 s versus 22.9 s
cumulative) — the opposite of the five-round median above, which is exactly
why the conclusions use medians and a fresh process per sample.

What the data says:

* **Aggregate throughput scales; single-search wall time does not.** Four
  physical cores give 3.9–4.2× the total nodes per second at fixed depth and
  3.47× the work in a fixed 5 s budget. But the wall-clock speedup of one
  *fixed-depth* search is much smaller: 1.29–1.33× at depth 4 with the
  hand-crafted evaluator, 1.20× with NNUE, and 1.20× on the midgame
  position. The shared TT helps, but everyone still walks the same tree.
* **Fixed-depth timing is the worst case for Lazy SMP.** Every worker runs
  the same deepening loop capped at the same depth, the master stops only
  when *its own* iteration completes, and `adopt_deeper_worker_result`
  accepts only a strictly deeper result — impossible when no worker may pass
  depth D. A worker that finishes first therefore cannot hand its result to
  the master; its only contribution is TT entries, which do help but far
  less than the duplicated tree costs. The depth-6 two-worker regression
  (0.79×) is the extreme case: the master still needs its own 13.9 M-node
  tree while sharing bandwidth with a duplicate search. Time-limited play is
  the fairer scaling measurement.
* **SMT adds little, and can hurt.** 8 logical threads on 4 cores are only
  ~1.19–1.33× faster at fixed depth 4/6 on the start position, and actively
  regress on the midgame position (0.72×) and with NNUE (0.79×): the
  hyperthreads share execution units and memory bandwidth, and the 36×36
  board already stresses the caches. Placement matters a lot: two workers
  forced onto the siblings 0/4 took 42.6 s at depth 6, versus 29.1 s on
  separate physical cores 0/1 and 23.3 s for one worker; `taskset -c 0-7`
  measured 28.0 s, so the default placement was already the good one. The
  two-worker regression is therefore contention, not misplacement.
* **The engine is bandwidth/cache-bound under SMT.** Eight workers burn 7.3×
  the CPU-seconds of one for 4.04× the fixed-time nodes (50.5 % efficiency),
  and 5.3–5.5× for at most 1.33× fixed-depth wall speedup. Per-thread node
  counts fall as workers overlap (at depth 4, 8.4 M total nodes with 8
  threads is only 3.3× the single-thread tree), so much of the extra CPU time
  is redundant work plus cache/TT traffic.
* **Scores, not just moves, need care.** At the 5 s budget every thread count
  returned `f34f10`, but one worker scored 26068 while 2–8 scored 43650 at
  the same nominal depth: history and TT state change which moves selective
  pruning drops, so fixed-depth scores are not comparable across thread
  counts. At fixed depth 4 every configuration returned `f34f10` (19030),
  but at depth 6 the 1-thread search returned `r33r4` (1507) while 4 and 8
  threads returned `r33r3` (28337). That is why the golden hashes above are
  single-threaded only.
* **Practical setting on this host:** for time-limited play, 2–4 workers are
  the safest choice; in the 5 s test four workers did 3.47× the work of one
  and eight added 16 % on top of that, at roughly 1.8× the CPU. For
  fixed-depth tests use one worker: extra threads can make the reported time
  worse and change the score. The engine default stays at 1 worker because
  that is the reproducible configuration; raise it per call when
  time-to-depth matters, and re-measure on hosts with more physical cores or
  no SMT.

Reproduce with, for example:

```bash
# one interleaved round of 1/2/4/8 workers, hand-crafted eval, start position;
# repeat five times, rotating the order to cancel host drift
for j in 1 2 4 8; do
  taskset -c 0-7 ./target/release/taikyokushogi-cli --net none -j "$j" -d 4 --go
done
# NNUE at depth 4, one worker count at a time
taskset -c 0-7 ./target/release/taikyokushogi-cli --net nets/tk-1m.tkn -j 4 -d 4 --go
# fixed 5 s budget (no depth cap) to measure completed work, not time-to-depth
taskset -c 0-7 ./target/release/taikyokushogi-cli --net none -j 4 -d 64 -t 5000 --go
```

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
