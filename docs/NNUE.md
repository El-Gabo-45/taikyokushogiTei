# NNUE evaluator

The engine can replace its hand-crafted evaluator with a neural network
("NNUE", efficiently updatable). This is the single reference for the
architecture, the file format, the tools and the quality gates. Everything
here is checked by tests; if code and this document disagree, that is a bug.

* Source: `src/eval/nnue/` (`mod.rs`, `arch.rs`, `classes.rs`, `format.rs`, `dump.rs`)
* Architecture constants (single source of truth): `rules/nnue_arch.json`
* Tool: `cargo run --release --bin nnue -- <command>`
* Training: `training/` (PyTorch)
* Licensing: engine code GPL-3.0-or-later; network files and data ODbL-1.0
  (see [`nets/LICENSE-ODbL.md`](../nets/LICENSE-ODbL.md))

## Using a network

```rust
use std::sync::Arc;
use taikyokushogi::{Board, Network};

let net = Arc::new(Network::load("nets/tk.tkn")?);   // raw .tkn or .tkn.zst; Err on any problem
let mut board = Board::initial();
board.set_network(Some(net));                         // evaluate()/search() now use it
let result = board.search(4, 0);
board.set_network(None);                              // back to the hand-crafted evaluator
```

The network is a value, not a global. One `Arc<Network>` can serve any number
of boards and threads, and two boards in one process can use different
networks (this is how `match_race netA=… netB=…` compares two networks).

Python (build with `--features python`):

```python
import taikyokushogi as t
net = t.PyNetwork.load("nets/tk.tkn")      # raw .tkn or .tkn.zst; ValueError on any problem
board = t.PyBoard(); board.setup_initial()
board.set_network(net)                     # board.set_network(None) detaches
board.search_py(3, 0)
```

The transposition table is keyed per evaluator (`Board::tt_key`), so entries
searched with one network, another network or the hand-crafted evaluator are
never mixed, which matters when two evaluators alternate in one process
(`match_race`).

CLI: `taikyokushogi-cli --net nets/tk.tkn …` or `setoption net <path|none>`.
`--net`/`setoption net` also accept a zstd-compressed `.tkn.zst`. Self-play:
`selfplay … --net nets/tk.tkn`. Head to head:
`cargo run --release --example match_race -- 400 3 3 0 6 nodes=100000 netA=a.tkn netB=b.tkn sprt=0:50`.
Web server: `TAIKYOKU_NET=nets/tk.tkn cargo run --release --features server
--bin taikyokushogi-server` (`none` disables it).

## Architecture "S"

| Part | Definition |
| --- | --- |
| Input features | one per *(plane, square)*, per perspective. `plane = class` for the perspective's own pieces, `C + class` for enemy pieces. `index = plane * 1296 + square`. **No king anchor, no hashing.** |
| Perspective | 0 = Black, 1 = White. White sees the board rotated 180° (`square → 1295 − square`). |
| Piece classes | the 301 piece types are folded into `C` classes (27 now) by movement pattern and value tier, see below. |
| Feature transformer | `i16` weights, `i32` accumulator of width 256 per perspective, plus 8 PSQT values per feature. |
| Activation | `clip(x) = clamp(x >> 6, 0, 127)` |
| Network input | `[side to move ∥ other side]` (512), then pairwise product `(a·b) >> 7` → 256 |
| Dense layers | 256 → 16 → 32 → 1, `i8` weights, `>> 6` and clamp 0..127 between layers; one set per output bucket |
| Output bucket | 8 buckets by total piece count; 7 ascending thresholds in `rules/nnue_arch.json` |
| Output | `(psqt_diff/2 + dense_out) / 16`, clamped to `±eval_limit`, in the engine's internal units (pawn = 500) |

`psqt_diff = psqt[stm][bucket] − psqt[other][bucket]`. All divisions truncate
toward zero. The integer forward pass is `Network::forward`; its pure-Python
twin is `training/quantized_forward.py`.

### Why this design for Taikyoku

* **No king anchor.** There is no check; a game ends when the last royal is
  captured. What endangers a royal is a long-range slider, not the geometry of
  400 pieces around it, and a king-relative feature space (1296× larger) would
  need hashing that destroys piece-square identity.
* **Classes, not 301 types.** Many types are rare (a piece type that exists
  once per side is seen in a handful of positions). Pieces with the same
  movement pattern and value tier share a feature row, so every row gets data.
* **180° rotation + `[stm ∥ other]`.** Both sides learn the same function, which
  doubles the effective data.
* **Output buckets by piece count.** A game goes from 804 pieces to a handful;
  one set of dense layers per phase.
* **PSQT inside the feature transformer.** Material is learned as part of the
  network, and the trainer starts it as a plain material count so only the
  correction has to be learned (see Training).

### Piece classes

`classes.rs` is a pure function of `pieces.rs`. Class key, in priority order:

1. royal · 2. range-capturing · 3. area/igui (lion-like) · 4. hook
2. non-sliders (steppers and jumpers) by value tier
3. orthogonal-only sliders by number of directions, forward-capable or not, and value tier
4. diagonal-only sliders · 9. mixed sliders by number of directions and value tier

Print the table with `nnue classes`. The result is frozen in
`rules/nnue_arch.json`; the test `class_map_matches_frozen_arch` fails if
`pieces.rs` changes it. Then run `nnue gen-classes`, which rewrites the JSON
(keeping the thresholds), and **retrain**: the class map is part of the
architecture hash.

## Single source of truth: `rules/nnue_arch.json`

Embedded in the binary (`include_str!`) and read by `training/arch.py`. It holds
the class map, the bucket thresholds, `eval_limit` and the scales. Nothing may
duplicate these values. `class_values` (mean material per class) is a training
hint and is *not* part of the hash.

The architecture descriptor is
`taikyoku-nnue-S;kb=1;planes=…;sq=1296;L1=256;ob=8;acc=i32;ftshift=6;act=clip0_127;pairwise=shr7;stack=16-32-1;classes=…;cmap=…;buckets=[…]`
and `arch_hash = SHA-256(descriptor)`. Rust and Python build the same string;
`nnue info` prints it.

## File format TKN1 v2

Little-endian, no padding, nothing after the last field:

```text
"TKN1" | u16 version=2 | [u8;32] arch_hash
| u32 kingbuckets=1 | u32 planes | u32 L1 | u32 out_buckets | u32 npiece
| u8  class_map[npiece] | u16 thresholds[7]
| i16 ft[dims*256] | i32 ft_bias[256] | i32 psqt[dims*8]
| i8 fc0[8*256*16] | i32 b0[8*16] | i8 fc1[8*16*32] | i32 b1[8*32]
| i8 fc2[8*32]     | i32 b2[8]
```

Matrices are `[input][output]`, per bucket. A current network is about 38 MB.
The canonical file is raw TKN1. `Network::load` also accepts the same image
inside a zstd frame (`.tkn.zst`): it detects the frame magic, decompresses it
in memory, and then applies the exact validation below. Compression is only a
distribution/transport choice, not a different format or version.
`Network::load` validates magic, version, hash, dimensions, class map,
thresholds, exact file size, and proves the `i32` accumulators cannot overflow.
Every failure is a distinct `NnueError` with a clear message; an old or
mismatching file is rejected, never loaded silently.

## Quantisation

Float → integer scales (the trainer's float model reproduces the integer
inference up to rounding, see `training/model.py`):

| Tensor | Scale | Type |
| --- | --- | --- |
| feature transformer weights and bias | ×64 | `i16`, `i32` |
| `fc0`, `fc1` weights and biases | ×64 | `i8`, `i32` |
| PSQT | ×16 | `i32` |
| `fc2` weights, biases | ×16 | `i8`, `i32` |

The dense-layer biases use the *same* scale as the products because the inputs
of those layers are plain integers 0..127. Export aborts if any weight
saturates (`--allow-clip` overrides).

## Incremental update

`Board::apply_move` adds and removes feature rows directly for every piece
moved, captured (also lion mid-captures, igui and range captures) or promoted.
There is no anchor, so no move ever forces a full refresh. Undo restores the
accumulator from a fixed ring of 256 snapshots: memory does not depend on the
game length, apply/undo never allocate, and an undo further back than the ring
refreshes from the board. A board without a network pays nothing.

## SIMD and CPU targets

The portable x86_64 build (the default and the baseline release archives)
contains the scalar feature transformer and forward pass plus runtime-dispatched
SIMD tiers. At each call the widest tier the CPU supports wins:

| Tier | Selected by | What it covers |
| --- | --- | --- |
| AVX-512 | `avx512f` + `avx512bw` | 512-bit forward pass, `add`/`sub` (16 lanes), occupancy `and`/`and_new` |
| AVX-512 VPOPCNT | `avx512vpopcntdq` | eight population counts per instruction (`vpopcntq`) |
| AVX2 | `avx2` | 256-bit forward pass, `vpmovsxwd` + `vpaddd`/`vpsubd` updates, occupancy `and`/`and_new` |
| AVX1 | `avx` | VEX/SSE4.1 codegen for the forward pass and updates, `vandps` occupancy `and`/`and_new` |
| SSE4.1 | `sse4.1` | 128-bit integer widening and NNUE updates |
| SSE3 | `sse3` | 128-bit forward/occupancy tier with SSE3 `lddqu` loads |
| SSE2 | `sse2` | 128-bit fallback for all NNUE and occupancy operations |
| scalar | always available | portable loops |

The checks are cached CPUID flags (`is_x86_feature_detected!`), so a single
binary runs on old CPUs and speeds up automatically on newer ones.
`Bitboard1296::count` uses `vpopcntq` on AVX-512 VPOPCNT CPUs and scalar
POPCNT otherwise, with a portable fallback. `and_new` writes its result
directly instead of copying `self` first, so `king_safety` touches each word
once per evaluation. `nnue::simd_backend()` reports the tier in use (shown by
the CLI `about` command).

Stable Rust does not expose an `avx10` target feature yet, so there is no
AVX10-specific tier: AVX10 CPUs use the AVX2 path (and AVX-512 where the CPU
advertises it). On aarch64 (Apple Silicon and ARM Linux) NEON is part of the
baseline target, so there is no runtime dispatch: the portable loops are
auto-vectorised by LLVM for the target CPU.

Release archives for Linux x86_64 add opt-in tuned builds (see the README
table): `-gnu-avx` (AVX1), `-gnu-v2`, `-gnu-v3`, `-gnu-v4` (AVX-512) and the
fully static `-musl-v2`/`-musl-v3`/`-musl-v4`. They compile the whole engine
at that microarchitecture level. For a local build tuned to the current
machine:

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --features server
```

## Debugging a network

Stockfish-style introspection of a single evaluation — for engine
development and research, not for playing:

```bash
# Full forward-pass report for one position (walks --plies random moves first)
cargo run --release --bin nnue -- explain nets/experimental-v1.tkn.zst \
    --tsfen "<TSFEN>" --plies 0

# Same breakdown from the CLI for the position you are inspecting
./target/release/taikyokushogi-cli --net nets/experimental-v1.tkn.zst "debug nnue"
```

`explain` prints, position by position:

| Line | Meaning |
| --- | --- |
| `net` | file, compression format and architecture hash |
| `pieces` / `bucket` | piece counts and the output bucket selected by them |
| `acc[stm]` / `acc[nstm]` | accumulator statistics per perspective: min/max/mean of the raw `i32` units and how many of the `L1` units clip to 0 or 127 |
| `psqt` | PSQT sum per perspective and the `term = (stm − nstm)/2` that enters the output layer |
| `dense` | output of the dense layers before the final division |
| `raw` | `(psqt_term + dense) / FV_SCALE` before clamping |
| `eval` | the clamped value `Board::evaluate()` returns |
| `parity` | the same position re-evaluated after a **full accumulator refresh** — `incremental == refresh` must hold; a mismatch means an apply/undo bookkeeping bug |
| `classic` | hand-crafted evaluator on the same position, for reference |

The library exposes the same report programmatically:
`taikyokushogi::nnue::explain(&board) -> Option<NnueExplain>` (built from
the board's attached network; `NnueExplain` carries every field above,
including both accumulators' [`AccStats`]). The CLI's `debug eval`
command is the hand-crafted counterpart — see
[CLI.md#debugging](CLI.md#debugging).

## Workflow

```text
make nnue-data      # self-play (games, depth, workers, time, --opening-plies, --net; the loop uses --nodes instead of time)
make nnue-gates     # bucket lock + unit gate on the data
make nnue-buckets   # calibrate thresholds once; changing them needs BUCKET_FORCE=1
make nnue-train     # train + export nets/tk.tkn (GPU when available)
make nnue-loop      # self-play -> warm-start train -> SPRT gate -> promote
make nnue-parity    # Rust vs Python integer reference, normal and thinned positions
make nnue-bench
make nnue-pack      # zstd-compress the net and write its .sha256
make nnue-verify-pack  # verify the checksum and that the engine loads the .zst
make nnue-smoke     # full pipeline on 20 tiny games: data -> gate -> GPU train -> verify
```

### Iterative generations

`training/nnue_loop.py` runs self-play, warm-start training, an SPRT gate and
promotion in a loop, keeping the newest `--keep` generation directories:

```bash
# Moderate first run (~130k samples): recalibrate buckets from generation 0
# data, train from scratch, promote without a gate (no incumbent).
make nnue-loop LOOP_WORK=gens/test LOOP_GENS=1 LOOP_KEEP=1 \
    LOOP_GAMES=400 LOOP_WORKERS=6 LOOP_CALIBRATE=1 LOOP_BASELINE= \
    LOOP_EPOCHS=2 LOOP_NO_REGISTER=1 NET=nets/tk-test.tkn

# Second iteration (~1.3M samples): warm start from the first network.
make nnue-loop LOOP_WORK=gens/1m LOOP_GENS=1 LOOP_KEEP=1 \
    LOOP_GAMES=4000 LOOP_WORKERS=6 LOOP_TRAIN_WINDOW=0 LOOP_EPOCHS=6 \
    LOOP_BASELINE=nets/tk-test.tkn \
    LOOP_SPRT_GAMES=400 LOOP_SPRT_ELO1=50 LOOP_SPRT_NODES=50000 \
    NET=nets/tk-1m.tkn

python3 training/nnue_loop.py --generations 1 --dry-run   # print commands
```

Self-play uses the current best network (diversity/adjudication enabled) and a
reproducible per-move node budget (`--nodes`, default 100000) rather than a
wall-clock limit. The SPRT gate uses the same node budget by default
(`--sprt-nodes 0` switches it back to the clock). Training reads the newest
`--train-window` generation directories (default 3) and warm-starts from the
incumbent with a smaller `--warm-lr` (default 5e-4). The challenger replaces
`--out-net` only when `match_race` accepts H1 (exit 0); the gate defaults to
400 games at `0:50` Elo because the high draw rate makes `0:10` at 200 games
almost always inconclusive. Inconclusive (exit 3) keeps the incumbent.
Promotions are registered in `models/manifest.json`; `gens/loop_state.json`
makes the loop resumable.

`--calibrate-first-gen` recalibrates the output buckets from the first
generation's data (matching the loop's adjudication/node flags) before
training. It changes the architecture hash, so it refuses to combine with a
baseline and requires a fresh work directory / `--out-net`. It writes the new
thresholds to `rules/nnue_arch.json` and re-freezes
`rules/nnue_buckets.lock.json`; commit both with the first network trained from
that architecture. `make nnue-loop` uses `NNUE_BASELINE` automatically when
that file exists; pass `LOOP_BASELINE=` to force a from-scratch run.

Sizing: roughly 330 samples per game with the loop flags (a measured 4,000-game
run produced 1,315,366 samples at 336.9 plies/game), so 400 games ≈ 130k
samples and 4000 games ≈ 1.3M. On a 6-worker machine phase 1 (400 games) took
about 34 minutes end to end, but phase 2 (4,000 games) needed about 11 hours of
self-play — budget for roughly double the naive linear estimate, since machine
load and time budgets vary.

### Training on a GPU

`training/train.py --device auto` picks **CUDA** when available, then **Apple
MPS** (Apple Silicon), then CPU. The CI lockfile installs CPU-only torch for
reproducibility — on the machine that actually trains, install a GPU build:

```bash
make nnue-gpu-setup           # NVIDIA ( CUDA 12.4 wheels by default )
# GPU_INDEX=https://download.pytorch.org/whl/cu121 make nnue-gpu-setup
make nnue-device              # prints torch version, CUDA/MPS availability and the chosen device
make nnue-train DEVICE=auto   # or DEVICE=cuda | mps | cpu
```

`--device-check` compares one fixed batch on CPU and on the selected device
before a long run (catches wrong-device transfers early):

```bash
python3 training/train.py data --device cuda --device-check --epochs 20 --out nets/tk.tkn
```

Checkpoints stay device-agnostic, so a run can be resumed on a different
machine. Generating the games (`make nnue-data`) still uses the Rust engine on
CPU; the GPU accelerates the **training** of the network from those games.

#### Detecting a GPU without CUDA/ROCm

CUDA/ROCm probing cannot see many perfectly good GPUs (e.g. an AMD Radeon
running on RADV/Vulkan, Intel Arc, or an Apple GPU). The Rust side has a
vendor-neutral detector built on `wgpu`/WebGPU:

```bash
cargo build --features gpu-detect --bin nnue
./target/debug/nnue gpu
#   [0] AMD Radeon RX 570 Series (RADV POLARIS10) [1002:67df] via Vulkan (compute)
#   [1] llvmpipe (LLVM ...) [10005:0000] via Vulkan (compute)
```

It enumerates Vulkan, Metal, DirectX 12 and OpenGL adapters and reports PCI
vendor/device ids. The same data is served by `GET /api/gpu` (when the server
is built with `--features server,gpu-detect`) and shown in the browser's
Diagnostics panel.

#### Training on any GPU with burn/Wgpu

For a GPU that PyTorch cannot use (e.g. AMD on RADV/Vulkan, Intel, Apple via
Metal), the Rust trainer runs autodiff on `burn`'s **Wgpu** backend — the same
Vulkan/Metal/DX12 adapter that `nnue gpu` reports:

```bash
make nnue-gpu-train DATA=data NET=nets/gpu_nnue.tkn GPU_EPOCHS=2 GPU_BATCH=512
# or directly:
cargo build --release --features gpu-wgpu --bin nnue
./target/release/nnue gpu-train data nets/gpu_nnue.tkn 2 512
```

It reads TKD1 samples, trains the full TKN1 "S" architecture (feature
transformer, PSQT and the three dense layers) in f32 on the GPU, quantises the
weights and writes a standard TKN1 v2 file that `Network::load` can use. The
fifth positional argument is a sample cap (`0` = every sample); batches are
built one at a time, so a real run can pass `0` over millions of samples. The
optional sixth positional argument is a TKN1 network to warm-start from
(required to have the same architecture hash); `make nnue-gpu-train` exposes
it as `GPU_INIT=nets/old.tkn`. The quick smoke run keeps `GPU_SAMPLES=2048`
only so it finishes in seconds. The PyTorch pipeline above
(`--device cuda|mps`) remains the production path where CUDA/MPS is available
and offers the label gates and checkpoint resume. Pass `--debug` to print
the loss of every batch while training (handy while debugging a run; it does
not change the training itself): the line includes the number of gradients
that reached the optimizer (`grads=9` is healthy, `grads=0` means no weights
can change), so a stalled run is obvious. `--lr L` overrides the default
learning rate of 2e-3 (`make nnue-gpu-train` exposes it as `GPU_LR`). The
trainer refuses to export a network if the first batch produces no gradients.

Measured on the reference machine for this pipeline — **AMD Radeon RX 570
(RADV POLARIS10)** through Vulkan, **8 GB VRAM**, 8-core CPU — training on
1,315,366 samples with batch 512 keeps the whole TKD1 corpus in **system RAM
(~4.6 GB)** plus one dense batch (~0.3 GB), and uses **~1.4 GB of VRAM**.
Budget at least 8 GB of system RAM for a million-sample corpus (16 GB is
comfortable); the next batch is built on one CPU core while the GPU trains, so
a free core matters more than CPU clock. A larger `--batch` grows both the
transient host buffer (286 MB at 512 × 69,984 f32) and VRAM use.

The steps below apply to both trainers (or run the `Makefile` commands by
hand). Details:

1. **Data.** `selfplay N depth max_moves workers time_ms --out DIR --opening-plies 8 --seed S [--net F]`.
   The engine is deterministic, so without `--opening-plies` every game is
   identical; the first plies are random legal moves and are not recorded.
   `--diversity-plies N --top-k K --temperature T` samples among the best
   `K` root moves for the first `N` searched plies (the stored label remains
   the root search score, not a sampled candidate's fail-low bound), and
   `--adjudicate*` ends clearly decided games early instead of playing to the
   move cap (the default material margin is 200,000 = 400 pawns, since a
   single Taikyoku capture can exceed a chess-sized margin). Describe
   the data: files are `TKD1` **v2** (see `training/dataset.py`): per position the
   side to move, result, search score, hand-crafted eval, ply, game id, the
   searched best move, a Zobrist hash and the piece list. v1 files remain
   readable (no move, hash 0). The hash enables duplicate removal; the move's
   capture/promotion flags enable tactical-label filtering in `train.py`.
2. **Unit gate** (`training/check_label_units.py`). Regresses the search score
   on the hand-crafted eval of the same positions: slope in [0.8, 1.25] and
   correlation > 0.9, otherwise training refuses to start. This catches a wrong
   label scale, which the parity gate cannot.
3. **Buckets** (`training/calibrate_buckets.py`): octiles of the piece count.
   Calibrate on *long* games (the thresholds must cover the whole range of the
   game, from 804 pieces down), then freeze them. The thresholds in the
   repository were calibrated on 300 depth-2 games that rarely went below 480
   pieces, so bucket 0 holds every endgame; recalibrate with deeper data.
   Thresholds are part of the architecture hash and are recorded in
   `rules/nnue_buckets.lock.json`; `--apply` refuses to change them without
   `--force`, and `train.py` refuses to run against a stale lock.
4. **Training** (`training/train.py`). Loss: MSE between `sigmoid(pred/SC)` and
   `λ·sigmoid(score/SC) + (1−λ)·(result+1)/2` (λ = 0.7). `SC` is chosen from the
   data so the median |score| maps to a 75 % win probability: Taikyoku pieces are
   worth 500..20000, so a fixed "N pawns" scale would saturate most labels.
   The PSQT starts as a material count (class values, royals capped at 30000)
   and has its own learning rate, because it must move by thousands of units.
   `--init` warm-starts from a TKN or `.pt` checkpoint, `--resume` also
   restores the optimizer/scheduler, and `--save-state` writes the resumable
   state. Duplicate positions and capture/promotion labels are dropped by
   default (`--no-dedup`, `--keep-tactical` disable this); `--bucket-balance`
   oversamples rare piece counts. A full generation can be automated with
   `training/nnue_loop.py` (self-play → train → SPRT → promote).
5. **Parity gate** (`training/parity_gate.py`). `nnue dump-positions` writes
   positions the engine evaluated incrementally (with `--thin`, random pieces
   are removed so every output bucket is exercised); Python recomputes feature
   indices, bucket and evaluation from the piece list with the integer
   reference. Any difference fails.

## What is verified

| Check | Where |
| --- | --- |
| incremental accumulator == full refresh over random walks, also for every legal lion/igui move, null moves and undo beyond the ring | `src/eval/nnue/tests.rs` |
| White perspective is a 180° rotation; feature indices unique and in range | Rust and Python tests |
| class map and class values equal the frozen JSON | `class_map_matches_frozen_arch` |
| loader rejects bad magic, old versions, truncated or extended files, wrong hash, class map or thresholds, overflow | `loader_rejects_*` |
| Rust and Python compute the same architecture hash | `training/test_pipeline.py` (`NNUE_BIN=…`) |
| float model ≈ integer reference after quantisation | `training/test_pipeline.py` |
| Rust == Python integer reference on thousands of positions | `parity_gate.py` |

## Licensing

The Rust and Python source code that implements, trains and exports the
evaluator is part of the engine and is licensed under GPL-3.0-or-later (see
[`LICENSE`](../LICENSE)).

The network files themselves (`.tkn` and `.tkn.zst`) and the data they encode
are a separate work licensed under the Open Database License (ODbL) 1.0; the
full text is in [`nets/LICENSE-ODbL.md`](../nets/LICENSE-ODbL.md). Redistributing
a network or a derivative database requires keeping the ODbL notices and
complying with its share-alike terms. The attribution notice is:

> Contains information from the Taikyoku Shogi NNUE network database, which is
> made available here under the Open Database License (ODbL).

## Current status (read this)

* The architecture, tools and gates are implemented and tested.
* **No strength gain has been demonstrated.** `nets/experimental-v1.tkn` was
  trained on 104k self-play positions (see `nets/README.md`): it predicts search
  scores slightly better than the hand-crafted eval (MSE 0.0077 vs 0.0081) but
  in 90 games at depth 2 it neither won nor lost against it (6-6-78 pooled), and
  the match harness showed a small A/B position bias. Train on far more and
  deeper data and run a long SPRT (`match_race … sprt=0:50` with a node budget,
  e.g. `… nodes=100000`) before claiming anything.
* Evaluation cost (release build, one core, measured with
  `cargo run --release --example nnue_speed`): about **0.5–0.9 µs** per
  `evaluate()` with an up-to-date accumulator (≈0.53 µs for
  `nets/gpu_nnue.tkn`, ≈0.88 µs for `nets/experimental-v1.tkn`) and about
  **100 µs** for a full accumulator refresh. The accumulator update on
  apply/undo is incremental. The first NNUE design documented about 3 ms per
  evaluation.
* Open question the tests cannot answer: whether 27 classes beat the 301
  individual types with a family factorisation. Test it with SPRT.
