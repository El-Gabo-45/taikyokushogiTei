# Performance plan and results: PGO, BOLT and movegen

Status: executed 2026-12-11 on engine `c7cabe3` plus the docs commit
`e342b70`, with a follow-up hot-path round on 2026-12-12 (§5). The working
tree carries the accepted movegen/board/TT changes, the PGO profile extension
(`scripts/pgo.sh`, `Makefile`) and these docs; nothing is committed.

Gating metric: retired instructions from `perf stat -e instructions` on
`bench_fixed 4` (2,595,247 nodes, initial position). Golden hashes that must
not change: `24b58e14e217469b` (depth 2) and `8d1947fbbbfbe6e2` (depth 4).
Cycles and wall time are confirmation only on this shared host.

## 0. Protocol: why interleaving is mandatory

Inside one `perf stat -r N` invocation the instruction estimate is stable to
±0.02–0.05 %. Across invocations of the *same binary* it drifts by up to
~0.5 % with host load: the preserved baseline binary measured 20.979 B early
in the session and 21.108 B forty minutes later. Absolute counts from
different sessions are therefore not comparable, even though every run prints
a tiny `+-` spread.

The protocol used below:

* keep each binary, copy it out of `target/`, and alternate old/new in one
  loop (`taskset -c 2`, one fresh process per sample);
* report the median of the **paired ratios**, not the ratio of two absolute
  medians;
* 4–5 pairs for instructions, 7 for time; every pair must move the same way
  before a cycle or time win is claimed;
* re-check both golden hashes on every build.

## 1. Movegen micro-wins (accepted)

### 1.1 Ray walk: unchecked subslices

`RayTable::ray` built `&self.data[start..start + len]` and the three walkers
then built `&ray[..limit]`. In the depth-3 callgrind profile the subslice cost
1.32 % of all instructions, `limit` another 1.08 %, and `ray()` added a second
bounds check per ray.

Change: `RayTable::ray` returns the slice through `get_unchecked`, backed by
a `debug_assert!` on the `(start, len)` invariant established in
`RayTable::new`; the walkers iterate `ray.get_unchecked(..limit)`, with
`limit` already clamped by `min(ray.len())`. Move order and contents are
unchanged.

Measured: **−1.46 % instructions** (20.979 → 20.673 B, n = 5, single-event
runs in one session).

### 1.2 Template-carried jump deltas

`jump_dest` read `JUMP_DELTA[code]` (a 49-byte global) on every flat-template
jump. Each `Template` already streams the code; the change adds a parallel
`jump_deltas: [i8; MAX_JUMP_DELTAS]` filled at template-build time through the
same `delta_code` mapping, so the generator reads the offset from the
template. `JUMP_VALID[code]` stays as the validity mask. `Template` grows by
32 B (1,024 templates → +32 KiB), which was measured, not assumed, to be
cheaper than the second load.

Measured: **−0.63 % instructions** (20.673 → 20.542 B, n = 5).

The 20.25 MiB per-square `JUMP_TABLE` of absolute destinations still exists,
but only as the special-piece fallback in `movegen/core.rs`; flat templates
have used the mask + offset path since the earlier change, so its reserved
size is not the flat-template working set.

### Result

Preserved binaries, interleaved (3 pairs, load ~2.4):

| Build | Instructions | Δ (median paired ratio) | Time |
| --- | ---: | ---: | ---: |
| pre-change baseline | 21.108 B | — | 3,448 ms (median of 7) |
| + ray walk + jump deltas | 20.655 B | **−2.1 %** | 3,443 ms (flat) |

The sequential single-event runs that were taken while developing the two
changes chain to −2.08 %, in agreement. The time difference is inside the
run-to-run spread, so this is an instruction win, not a measured speedup.
Both golden hashes are unchanged and the full test suite passes.

### 1.3 Rejected in passing

* Replacing the `apply_move` PSQT `min(511)` clamp with a mask: **+0.56 %**
  instructions (21.225 B, n = 4). Reverted earlier; do not retry without new
  evidence.
* `dedup_piece_range` (1.47 % of instructions) still needs an exhaustive
  static-disjointness proof for special-piece atoms; not attempted.

## 2. PGO: confirmed, but the profile must include NNUE

### 2.1 The current pipeline is a clear win for the classical bench

`make pgo` / `scripts/pgo.sh` flow with stock flags (no BOLT instrumentation),
profiling `bench_fixed 4 5` three times without a network (the script also
runs `microbench`) and merging with the rustup `llvm-profdata`:

| Pair | Instructions | Δ (median paired ratio) | Cycles | Time |
| --- | ---: | ---: | ---: | ---: |
| no PGO → PGO | 20.655 → 19.268 B | **−6.7 %** (5/5 pairs) | −6.4 % | −6.2 % (7/7 pairs) |

Both golden hashes are unchanged. This is the cheapest build-level lever
measured so far, and it needs no new tooling.

### 2.2 It regresses NNUE play, because the profile has no NNUE samples

The deterministic bench searches with the **hand-crafted evaluator**: no
network is attached to its boards, so the PGO profile never executes the NNUE
kernels. LLVM then treats that code as cold. Measured with the shipped CLI
(`--net nets/tk-1m.tkn --depth 4 --go`, same 2,639,314 nodes and move in all
builds, two runs per build):

| Build | NNUE depth-4 instructions | Δ vs no PGO | Cycles | Time |
| --- | ---: | ---: | ---: | ---: |
| no PGO | 69.63 B | — | 35.33 B | ~9.56 s |
| PGO, bench-only profile (pre-change script) | 78.38 B | **+12.6 %** | 36.99 B | ~10.00 s |
| PGO, bench + NNUE profile | 67.35 B | **−3.3 %** | 33.84 B | ~9.15 s |

The regression is real and reproducible (four pairs in the example binary and
two with the CLI, all agreeing). The same mixed profile costs only **+0.66 %**
instructions on the hand-crafted bench relative to the bench-only profile
(chained, that is ≈ −6.1 % versus no PGO), so it is the better default for an
engine that plays with a network.

### 2.3 Pipeline change

`scripts/pgo.sh` now also profiles a net-attached depth-4 search:

```bash
PGO_NET=/path/to/network.tkn scripts/pgo.sh   # explicit
scripts/pgo.sh                                # tries the published net, else warns
```

The script uses `PGO_NET`, else `nets/experimental-v1.tkn[.zst]`, and prints
a warning when no compatible network is available (the build then remains a
classical-eval-only profile). It probe-loads the file at depth 1 first, so an
architecture mismatch is a warning, not a failed build — this checkout's
published `nets/experimental-v1.tkn` is rejected by the current engine
(`class map, thresholds or layout changed`), and the measurements above used
the local `nets/tk-1m.tkn`. The instrumented NNUE run adds ~10 s to the
profile collection. PGO stays **opt-in**: a 2–3 min instrumented build, not
bit-reproducible, and the shipped profiles remain the generic ones.

## 3. BOLT: viable, but no add-on over PGO

Measured on the pre-change tree with a BOLT-compatible build on *both* sides
(`CARGO_PROFILE_RELEASE_STRIP=none`,
`RUSTFLAGS="-C link-arg=-Wl,--emit-relocs -C force-frame-pointers=yes"`), so
the percentages isolate the optimizer:

| Build | Instructions | Δ | Median time (5 interleaved rounds) |
| --- | ---: | ---: | ---: |
| plain (BOLT flags) | 21.189 B | — | 3,194.8 ms |
| + BOLT | 20.965 B | −1.06 % | 3,111.3 ms |
| + PGO | 19.953 B | −5.83 % | 3,090.7 ms |
| + PGO + BOLT | 19.964 B | +0.05 % vs PGO | 3,116.8 ms |

BOLT reordered 46 of 638 functions and split ~44 % of the bytes as cold; the
search result was identical in all four builds. The host was at load ≈13, so
the time column cannot separate a 1 % layout effect from scheduler noise; the
instruction column is the evidence.

**Decision: do not ship BOLT.** It is viable on this toolchain, but on top of
PGO it is instruction-neutral. These rows are not comparable with the
stock-flag rows above: the BOLT-compatible build itself costs about 1 %
versus the stock build at the same source (frame pointers plus session
drift), which is exactly why the experiment compared four builds that all
used the same flags.

If it is ever retried, the working recipe is:

```bash
BOLT=/tmp/opencode/bolt/root/usr/lib/llvm-21/bin   # llvm-bolt + bolt-21 (Ubuntu universe)
BIN=target/release/examples/bench_fixed

CARGO_PROFILE_RELEASE_STRIP=none \
RUSTFLAGS="-C link-arg=-Wl,--emit-relocs -C force-frame-pointers=yes" \
    cargo build --release --example bench_fixed

perf record -F 20000 -e cycles:u -o /tmp/perf.data -- "$BIN" 6
"$BOLT/perf2bolt" -nl -p /tmp/perf.data -o /tmp/perf.fdata "$BIN"   # -nl is mandatory: no LBR here
"$BOLT/llvm-bolt" "$BIN" -o /tmp/bench_fixed.bolt \
    -data=/tmp/perf.fdata \
    -reorder-blocks=ext-tsp -reorder-functions=hfsort \
    -split-functions -split-all-cold -use-gnu-stack
```

Pin the BOLT version in CI: rustc 1.100.1 uses LLVM 23.1.5 and BOLT 21.1.8
accepted the binary, but that is not guaranteed across rustc majors.

## 4. Diagnostics

### 4.1 Hardware counters (current build, depth 4)

One grouped `perf stat -r 5` run; the grouped estimate differs from the
dedicated single-event runs by ~0.2 %, so only the derived rates are used
here:

| Event | Count | Derived |
| --- | ---: | --- |
| cycles | 10.884 B ±0.95 % | IPC ≈ 1.89 |
| instructions | 20.620 B ±0.20 % | |
| branches | 3.212 B ±0.14 % | |
| branch-misses | 47.3 M ±0.90 % | 1.47 % of branches |
| L1-dcache-loads | 4.942 B ±0.05 % | |
| L1-dcache-load-misses | 307.9 M ±0.35 % | 6.23 % of loads |
| LLC-loads | 81.8 M ±2.82 % | 1.65 % of loads (miss counter unsupported) |
| dTLB-loads | 4.954 B ±0.16 % | |
| dTLB-load-misses | 15.8 M ±0.43 % | 0.32 % of loads |

The picture is a latency-bound, branchy workload, not a bandwidth-bound one:
the L1 miss rate is moderate, LLC load traffic is low, and dTLB misses are
rare. Nothing here justifies a layout rewrite.

### 4.2 TT size: locality is real but not a free win

The first sweep used `--hash` and was **invalid**: `bench search` builds its
own `Searcher` and ignores the CLI's table. Redone with an explicit
`Searcher` and a fresh process per size (3 runs each, depth 4):

| Requested TT | Nodes | Median time |
| --- | ---: | ---: |
| 16 MiB | 2,595,247 | 2,544 ms |
| 32 MiB | 2,595,247 | 2,577 ms |
| 64 MiB | 2,595,247 | 2,614 ms |
| 128 MiB | 2,595,247 | 2,656 ms |
| 256 MiB | 2,595,247 | 2,705 ms |

At depth 4 the node count is TT-size invariant, so this isolates memory
effects: 16 MiB is **−5.9 % time** versus 256 MiB, with 20.338 vs 20.650 B
instructions, 6.5 vs 15.0 M dTLB misses and 16.9k vs 111.5k page faults.
That instruction gap is page-fault work (≈95k faults × ~3.3k instructions),
not extra searching.

At depth 6 the invariance breaks: 16 MiB searches 13,823,086 nodes versus
13,530,747 for 256 MiB (**+2.2 %**) and the time advantage disappears
(~20.5 vs ~20.4 s). Hit rate starts to matter. **No default change**: the
depth-4 locality win does not generalize, and a hash-size change would need a
match/SPRT test, not this benchmark.

### 4.3 Ply buffers

Temporary instrumentation of `SearchPool::put` (since removed), depth 4 and
depth 6 from the initial position:

| Buffer | Reserved | Max depth 4 | Max depth 6 |
| --- | ---: | ---: | ---: |
| `moves` | 900 | 303 | 803 |
| `caps` | 96 | 499 | 499 |
| `cap_scores` | 96 | 499 | 499 |
| `cap_keys` | 96 | 499 | 499 |
| `scored` | 900 | 303 | 803 |

The capture arrays exceed their reservation by 5× and grow once per ply
(96 → 192 → 384 → 768); the capacity is then retained for the whole search,
so this is a one-time cost at the first deep node per ply, not per-node
allocation. `moves`/`scored` keep ~11 % headroom at depth 6. No action now;
if these constants are ever retuned, use 512 for the three capture arrays.

### 4.4 NNUE versus hand-crafted evaluation

Same depth-4 initial-position search, net attached (`nets/tk-1m.tkn`). The
trees differ (hand-crafted: score 19030, `(33,5)->(9,5)`; NNUE: score 0,
`e34f33`), so compare per node:

| Evaluator | Nodes | Instructions | Per node | Cycles |
| --- | ---: | ---: | ---: | ---: |
| hand-crafted | 2,595,247 | 20.66 B | 7,959 | 10.83 B |
| NNUE | 2,639,314 | 69.63 B | 26,380 | 35.33 B |

NNUE costs **3.3× the instructions per node** and ~3.3× the cycles. With a
network attached, evaluation dominates; movegen micro-wins have a smaller
relative payoff in real play, and a PGO profile that ignores NNUE is
misleading (see §2.2). This also means the golden bench measures the
classical path by construction.

## 5. Hot-path round: unchecked accessors, path-scan repetition, TT early exit

Follow-up round on 2026-12-12, starting from the §1 result (20.655 B). Every
row is an interleaved A/B of preserved binaries with the golden hashes
re-checked; the cumulative row is the median paired ratio of 5–7 pairs.

### 5.1 Repetition counting from the live path

The old `RepetitionMap` did one random probe per `apply_move` *and* one per
`undo_move`, on a table that grows with the whole search. The replacement
recomputes the count by walking the undo stack backwards, limited to
`no_progress_plies`: a capture or promotion is irreversible, so no position
before one can equal the current position (side to move included). The
parent's count rides in `UndoInfo`, so undo is a plain restore.

`RepetitionMap` is kept under `#[cfg(test)]` as the reference model. Its
existing unit tests still run, and a randomized board-level test compares the
windowed path scan against a full-path count over apply *and* undo (it asserts
that the walk actually sees captures and promotions).

Measured: 20.668 → 20.524 B, **−0.70 %** instructions.

### 5.2 Compact-list invariant: drop the dead checks

All three generators skipped `INVALID_SQ` entries and empty cells from the
piece list on every piece of every node. The list is compact by construction:
`piece_list_len` never includes the `INVALID_SQ` tail left by swap-remove, and
every live entry names a non-empty cell. The skips are now `debug_assert!`s.

Measured: 20.524 → 20.230 B, **−1.44 %** instructions.

### 5.3 Bounds-check-free generator accessors

Three tiny accessors replace per-iteration checks in the hot loops:

* `template_for` indexes `templates()[pt][color]` unchecked (piece IDs are
  `< 512`, colour is 0/1);
* `jump_atoms` / `slide_atoms` slice a template by its `u8` count without a
  bounds check (the counts are capped by `build_template`);
* `cell_at` reads `board.cells[sq]` unchecked (squares come from ray/jump
  tables or the compact piece list).

Measured: template lookup 20.230 → 20.055 B (**−0.86 %**); cell reads
20.064 → 19.578 B (**−2.42 %**).

### 5.4 Iterate the piece list as a slice

`moving_piece_list` returns the live prefix as a slice, removing an indexed
bounds check per piece in the three generator entry points.

Measured: 19.570 → 19.528 B, **−0.21 %** instructions.

### 5.5 TT bucket early exit

`store` fills the first empty slot of a bucket and no entry is ever deleted,
so a zero key during a probe means the rest of the bucket is empty as well.
The probe now breaks instead of scanning the remaining slots.

Measured: 19.529 → 19.482 B, **−0.25 %** instructions.

### 5.6 Unchecked piece-list maintenance

`remove_sq_from_piece_list` / `add_sq_to_piece_list` run for every moved and
captured piece. Their square index comes from the board and the colour is
always 0/1, so the index and slice checks are pure overhead; they are read
through `get_unchecked` with `debug_assert!`s. The same treatment for the
royal list and the occupancy arrays was measured worse and reverted (§5.7).

Measured: 19.481 → 19.317 B, **−0.84 %** instructions.

### Result

| Step | Instructions | Δ |
| --- | ---: | ---: |
| §1 build (ray walk + jump deltas) | 20.663 B | — |
| path-scan repetition | 20.524 B | −0.70 % |
| drop dead compact-list checks | 20.230 B | −1.44 % |
| unchecked template lookup | 20.055 B | −0.86 % |
| unchecked cell reads in generators | 19.578 B | −2.42 % |
| slice-iterated piece list | 19.528 B | −0.21 % |
| TT bucket early exit | 19.482 B | −0.25 % |
| unchecked piece-list add/remove | 19.317 B | −0.84 % |
| **cumulative (median of 5 pairs)** | **19.310 B** | **−6.5 %** |

Both golden hashes are unchanged (`24b58e14e217469b`, `8d1947fbbbfbe6e2`),
`perft(2) = 261150`, `perft(3) = 143266370`, `stress_undo` reports
`mismatches=0`, and the release test suite passes. Time stayed inside the
run-to-run spread; as in §1 this is an instruction win, not a measured
speedup. PGO still composes with it (same profile, same pipeline).

### 5.7 Rejected in this round

Each experiment was built, measured against the preserved accepted binary,
and reverted when the paired ratios did not move the same way.

* `cell_at` / `set_cell` inside `apply_move` / `undo_move`:
  **+0.9 %** (19.572 → 19.748 B). The compiler already hoists or elides those
  checks around the loop-carried indices; the unsafe accessors only added
  aliasing barriers.
* Unchecked range-capture destination read/write: **+0.15 %**.
* Unchecked royal-list and occupancy arrays in apply/undo: **+0.65 %**.
* Occupancy-only variant of the same change: +0.02 % (neutral).
* Hoisting the `JUMP_VALID[sq]` load out of the jump-atom loop and indexing
  the destination directly: +0.04 % (neutral); the `jump_dest` call already
  keeps the mask load in a register.

## 6. Ranked next steps

1. **Use the extended PGO profile** (§2.3): it is the only measured win that
   survives with the network attached. Re-run the depth-4 NNUE A/B on a quiet
   host and with a current-architecture network (the published
   `experimental-v1` is stale; the measurements used `tk-1m.tkn`).
2. **Profile the NNUE accumulator update itself.** It is the largest single
   block in the NNUE instruction count; `callgrind` on
   `--net nets/tk-1m.tkn --depth 4 --go` would rank the refresh/update/infer
   split. This is a profiling task first, not a code change.
3. **Do not touch `apply_move`'s clamp or static dedup** without new evidence
   (see §1.3).
4. **Do not change the default TT size** on the strength of the depth-4
   sweep; test it with matches if at all.
5. Only then revisit structural layout work (ray data, buffer sizes, TT
   buckets), with counters on a quiet host.

## 7. Acceptance and reporting

* Instruction delta ≥0.2 %, at least 4–5 interleaved pairs, spread quoted;
  golden hashes unchanged.
* No test deletions or weakened assertions.
* Cycle/time claims only when every paired sample agrees; otherwise report
  instructions and say the time is inconclusive.
* Rejected experiments go to `BENCHMARKS.md` with their numbers.
* Throwaway build trees (`target/bolt`, `target/pgo-*`) are removed once the
  A/B is recorded.
