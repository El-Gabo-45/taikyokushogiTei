# NNUE training pipeline

This directory trains the NNUE **"S"** evaluator used by the Rust engine and
exports it as a **TKN1 v2** `.tkn` network that `src/eval/nnue/` loads.

The architecture is documented in full in [`docs/NNUE.md`](../docs/NNUE.md);
this file covers the training workflow.

## Credits

The NNUE architecture "S" — class-based `(plane, square)` features, 180°
rotation for the second perspective, output buckets selected by total piece
count, and the TKN1 network container — follows the design documented by
**[Belzedar94/TaikyokuShogi-Stockfish](https://github.com/Belzedar94/TaikyokuShogi-Stockfish)**
(GPL-3.0), in particular `docs/nnue-taikyoku-s.md`, `rules/nnue_classes.json`
and `rules/output_buckets.json`. Credit for the architecture belongs to that
project.

The implementation in this repository is independent: the Rust inference,
the Python trainer, the class map and the frozen `rules/nnue_arch.json`
(27 classes, 8 buckets) are this engine's own. Network files are not
interchangeable between the two projects — TKN1 is versioned and every file
carries an architecture hash.

The training code is part of the engine and is licensed under
GPL-3.0-or-later. The network files it exports (`.tkn`/`.tkn.zst`) and the
data they encode are a separate work licensed under the Open Database License
(ODbL) 1.0; see [`nets/LICENSE-ODbL.md`](../nets/LICENSE-ODbL.md).

## What is in this directory

| File | Role |
| --- | --- |
| `arch.py` | Loads `rules/nnue_arch.json`; architecture constants, arch hash, output buckets |
| `dataset.py` | Reader for the `TKD1` self-play files (`samples_*.bin`) |
| `features.py` | Vectorised feature indices; must match `Network::feature_index` in Rust |
| `model.py` | PyTorch model (`TKNet`); float forward pass mirrors the integer inference |
| `train.py` | Training loop, label gate, validation and final export (`--device cpu|cuda|mps|auto`) |
| `warm_start.py` | Loads a TKN1 or PyTorch checkpoint into float weights; resumes optimizer/scheduler |
| `bucket_lock.py` | Freezes/checks the bucket thresholds in `rules/nnue_buckets.lock.json` |
| `nnue_loop.py` | Iterative self-play → train → SPRT → promote loop with a sliding data window |
| `device_info.py` | Reports torch version, CUDA/MPS availability and the device `auto` would choose (`make nnue-device`) |
| `export.py` | Quantises a trained model and writes the TKN1 v2 file |
| `tkn.py` | TKN1 v2 reader/writer (layout documented in the module docstring) |
| `quantized_forward.py` | Pure-Python integer reference used by the parity gate |
| `check_label_units.py` | Gate: search-score labels must be on the engine's scale |
| `calibrate_buckets.py` | Computes the output-bucket thresholds from real games (frozen after first use) |
| `parity_gate.py` | Rust-vs-Python integer parity on dumped positions |
| `test_pipeline.py` | Unit tests for the Python side |

The single source of truth for the architecture is
[`rules/nnue_arch.json`](../rules/nnue_arch.json). It is embedded in the Rust
binary with `include_str!` and read by `training/arch.py`; nothing here
hard-codes the class map, thresholds or scales.

## Architecture in brief

| Part | Value in this repository |
| --- | --- |
| Piece classes | 27 (frozen class map, 302 entries including the unused index 0) |
| Input planes | 54 (`2 × 27`), no king anchor and no feature hashing |
| Feature index | `plane × 1296 + square`; White uses `square → 1295 − square` |
| Feature transformer | `i16` weights, `i32` accumulator of width `L1 = 256` per perspective |
| PSQT | 8 values per feature, one per output bucket |
| Dense stack | `[stm ∥ other]` (512) → pairwise product → 256 → 16 → 32 → 1, `i8` weights |
| Output buckets | 8, selected by total piece count (`thresholds_pieces` in the JSON) |
| Output | `(psqt_diff / 2 + dense_out) / 16`, clamped to `eval_limit = 250000` |
| Network file | TKN1 v2, about **38.1 MB** |

`Board::apply_move` / `undo_move` maintain the accumulator incrementally; no
move forces a full refresh. There is no global NNUE switch: the network is
attached to a board with `Board::set_network(Some(Arc<Network>))`.

## Requirements

- Rust toolchain (the workspace's normal requirements).
- Python 3.11+ with `torch>=2.0` and `numpy>=1.24`:

```bash
python3 -m pip install -r training/requirements.txt
```

For **reproducible installs** (what CI and the parity gates use) there is a
pinned lockfile, `training/requirements-lock.txt`; it fixes the exact
torch/numpy pair the current nets were verified against (numpy gets a
version per Python branch via environment markers, since numpy 2.5 needs
Python 3.12+):

```bash
python3 -m pip install -r training/requirements-lock.txt \
    --index-url https://download.pytorch.org/whl/cpu \
    --extra-index-url https://pypi.org/simple
```

### Training devices

The PyTorch trainer runs on **CPU, CUDA or Apple MPS**: `train.py --device
auto` picks CUDA → MPS → CPU. Run `make nnue-device` to see what `auto` would
choose, and `make nnue-gpu-setup` to install a CUDA-enabled torch on an NVIDIA
machine (the pinned CPU lockfile is used for reproducible CI runs). A pilot
network trains in about 6 minutes on one CPU core.

For a GPU that PyTorch cannot use (AMD on RADV/Vulkan, Intel, Metal), the
Rust trainer runs autodiff on `burn`/Wgpu:
`make nnue-gpu-train NET=nets/gpu_nnue.tkn GPU_SAMPLES=2048`. Pass
`GPU_SAMPLES=0` to train on the whole directory: batches are built on demand,
so memory stays constant even for millions of samples. `GPU_INIT=nets/old.tkn`
warm-starts from an existing network (same architecture hash). It writes the
same TKN1 v2 format — verify any network with `nnue verify <file>`. See
[`docs/NNUE.md`](../docs/NNUE.md#training-on-any-gpu-with-burnwgpu). Pass
`--debug` to print the loss of every batch while training (including how many
gradients reached the optimizer); `--lr L` overrides the default 2e-3.

Measured reference run: AMD Radeon RX 570 (RADV POLARIS10, 8 GB VRAM) via
Vulkan, 1,315,366 samples, batch 512 → ~4.6 GB system RAM for the corpus
plus ~0.3 GB for the current batch, and ~1.4 GB VRAM. Budget 8 GB+ of RAM for
a million-sample corpus.

## Workflow

The `Makefile` wraps the whole pipeline:

```bash
make nnue-data      # self-play -> data/samples_*.bin (TKD1 v2)
make nnue-gates     # bucket lock + label-unit gate
make nnue-buckets   # calibrate thresholds (frozen: needs BUCKET_FORCE=1 to change)
make nnue-train     # train + export nets/tk.tkn (device from DEVICE=auto)
make nnue-loop      # self-play -> warm-start train -> SPRT -> promote, on repeat
make nnue-device    # report CUDA/MPS availability
make nnue-gpu-train # alternative: burn/Wgpu trainer (any Vulkan/Metal GPU)
make nnue-pack      # zstd-compress the net + write its .sha256
make nnue-verify-pack  # check the checksum and load the compressed net
make nnue-parity    # Rust vs Python integer parity (normal + thinned positions)
make nnue-bench     # evaluations/s and apply+undo overhead
make nnue-test      # Rust tests + Python pipeline tests
make nnue-smoke     # end-to-end: 20 games -> gate -> GPU train -> verify (in /tmp)
```

Useful overrides: `make nnue-data GAMES=800 DEPTH=3 WORKERS=8`,
`make nnue-train EPOCHS=20 NET=nets/run2.tkn`.

### 1. Generate self-play data

```bash
cargo build --release --bin selfplay
./target/release/selfplay 400 3 0 4 500 --out data --opening-plies 8 --seed 1
```

Positional arguments:

```text
selfplay <games> <depth> <max_moves> <workers> <time_limit_ms>
         [--out DIR] [--opening-plies N] [--seed S] [--net FILE.tkn] [--nodes N]
         [--adjudicate] [--adjudicate-margin N] [--adjudicate-plies N]
         [--adjudicate-draw-margin N --adjudicate-draw-plies N]
         [--adjudicate-score-margin N --adjudicate-score-plies N]
         [--diversity-plies N --top-k K --temperature T]
         [--no-dedup] [--filter-tactical] [--max-abs-score N]
```

- `max_moves = 0` means unlimited; `--nodes N` replaces depth with a node
  budget (`0` = use depth).
- The engine is deterministic, so **without** `--opening-plies` every game is
  the same. The opening plies are random legal moves and are not recorded.
- `--diversity-plies N` samples among the top `--top-k` root moves with a
  softmax temperature for the first `N` searched plies. This produces more
  varied games than pure greedy play; the move is still searched, and the
  stored label is always the position's root search score (a non-best
  candidate's score is only a fail-low bound). Temperature is in engine units
  (pawn = 500), so values around 100–250 are a fraction of a pawn.
- `--adjudicate*` ends clearly decided games early (score margin sustained for
  a number of plies) instead of playing to the move cap. The default material
  margin is 200,000 (400 pawns) because a single Taikyoku capture can be worth
  more than a chess-sized 30-pawn margin; a smaller margin ends games before
  they produce any endgame positions.
- `--net` makes self-play use a network; omit it to generate data from the
  hand-crafted evaluator + search labels. The loop passes the current best
  network so each generation is trained on its own predecessor's games.
- **Game ids are unique across runs.** Each run reserves its id range in
  `DIR/selfplay_next_game_id.txt` (cross-checked against the SQLite max id),
  so running self-play twice into the same directory continues at id N
  instead of restarting at 0 — no more SQLite primary-key collisions and no
  games from different runs sharing a `game_id` in the trainer's split.
  The run also fails with a non-zero exit code if the writer or the database
  loses data (e.g. full disk) instead of reporting success.
- Output: `data/samples_*.bin` plus `data/games.db`.

Each sample is a `TKD1` **v2** record (see `dataset.py` for the exact byte
layout): side to move, result, search score, hand-crafted eval, ply, game id,
the best move (`from`, `to`, promotion and capture flags), a Zobrist position
hash, and the piece list `(square, piece_type | color << 9)`. Scores are from
the side to move, in engine units (pawn = 500). v1 files remain readable and
simply report “no move” and hash 0, so old datasets keep working.

The hash lets the trainer drop duplicate positions; the capture/promotion
flags let it drop tactical labels, which are noisy as static-evaluation
targets. Deduplication is on at generation and training by default
(`--no-dedup`). Tactical positions are **kept in the files** by default so
the trainer can decide later (`--filter-tactical` opts into filtering during
generation; training filters by default and `--keep-tactical` disables it).

### 2. Label-unit gate

```bash
python3 training/check_label_units.py data
```

It regresses the search score on the hand-crafted eval of the same positions;
the slope must stay in `[0.8, 1.25]` and the correlation must be `> 0.9`.
This catches label-scale bugs that parity checks cannot see. `train.py` runs
the same gate automatically unless `--skip-unit-gate` is passed.

### 3. Calibrate output buckets

```bash
python3 training/calibrate_buckets.py data --apply
cargo build --release --bin nnue --bin selfplay
```

The thresholds are octiles of the piece count observed in the data. They are
frozen into `rules/nnue_arch.json`, which is embedded in the binary, so the
Rust tools must be rebuilt afterwards. Calibrate on **long** games: the pilot
data rarely went below 480 pieces, so its bucket 0 covers every endgame.

Bucket thresholds are part of the architecture hash, so changing them
invalidates every existing network and warm start. After the first
calibration they are recorded in `rules/nnue_buckets.lock.json`; `--apply`
refuses to change them unless `--force` is given (and a forced run re-freezes
the lock). `make nnue-gates` checks the lock, and `train.py` refuses to run
against a stale one unless `--no-bucket-lock` is passed.

```bash
python3 training/bucket_lock.py --check   # exit 1 if stale/missing
python3 training/bucket_lock.py --show
```

### 4. Train and export

```bash
python3 training/train.py data --out nets/tk.tkn --epochs 10 --batch 512
```

`train.py` validates, trains and writes the TKN1 file in one step. Important
flags:

- `--lambda 0.7` — weight of the search score vs the game result target.
- `--scale SC` — sigmoid scale; by default chosen from the data
  (median `|score|` maps to a 75% win probability).
- `--psqt-lr 2.0`, `--bias-lr 1.0` — separate learning rates; the PSQT starts
  as a material count (`model.init_material`) and must move by thousands of
  engine units.
- `--checkpoint checkpoints/latest.pt` — save the float `state_dict` after
  every epoch.
- `--checkpoint-best checkpoints/best.pt` — additionally save the
  best-validation state. The TKN export always uses the best-validation
  epoch (a later epoch can overfit and validate strictly worse), so the
  shipped network is never a downgrade of an earlier epoch.
- `--device cpu|cuda|mps|auto` — training device (`auto` picks CUDA when
  available). Use `--device-check` once on a new GPU box: it compares one
  batch on CPU vs CUDA and refuses to train on an inconsistent transfer.
- `--allow-clip` — allow exporting a network whose weights saturate their
  integer types. Prefer fixing the training instead.
- `--max-abs-score 100000` — drop mate-like labels (the default).
- `--init FILE` — warm-start the weights from a `.tkn` network (dequantised)
  or a PyTorch checkpoint. The architecture hash of a `.tkn` is validated.
- `--resume FILE` — restore weights, optimizer, scheduler and epoch from a
  `--save-state` checkpoint, so an interrupted run continues exactly.
- `--save-state FILE` — write the resumable state after every epoch.
- `--bucket-balance` — oversample rare piece-count buckets while training.
- `--log-csv FILE` — append `epoch,train,val,lr,seconds` rows.
- `--keep-tactical` / `--no-dedup` — disable the v2 capture/promotion and
  duplicate-position filters (both are on by default).

A typical iterative run:

```bash
python3 training/train.py data --out nets/gen1.tkn \
  --init nets/tk.tkn --save-state checkpoints/gen1.pt --bucket-balance
python3 training/train.py data --out nets/gen2.tkn \
  --resume checkpoints/gen1.pt
```

The loss is MSE between `sigmoid(pred / SC)` and
`λ · sigmoid(search_score / SC) + (1 − λ) · (result + 1) / 2`.

To export an existing `.pt` checkpoint later, use the same validated exporter
as the training pipeline:

```bash
python3 training/export_checkpoint.py checkpoints/best.pt --out nets/tk.tkn
# or: make nnue-export-checkpoint CHECKPOINT=checkpoints/best.pt NET=nets/tk.tkn
```

The `.pt` files are float training state dictionaries, not engine-loadable
networks. Export produces a quantized TKN1 `.tkn` file and applies the same
saturation guard as normal training.

### 5. Parity gate

```bash
cargo run --release --bin nnue -- dump-positions \
    --net nets/tk.tkn --n 2000 --seed 11 --out /tmp/tk_pos.jsonl
cargo run --release --bin nnue -- dump-positions \
    --net nets/tk.tkn --n 2000 --seed 12 --thin --out /tmp/tk_pos_thin.jsonl

python3 training/parity_gate.py --net nets/tk.tkn --positions /tmp/tk_pos.jsonl
python3 training/parity_gate.py --net nets/tk.tkn --positions /tmp/tk_pos_thin.jsonl
```

`--thin` removes random pieces so every output bucket is exercised. The gate
recomputes feature indices, the bucket and the integer evaluation in Python;
any difference is a failure. This catches Rust/Python drift in the feature
encoding or quantisation.

### 6. Admission and promotion

After training/export, the deploy targets verify the candidate and baseline
with the Rust NNUE loader, compare them through real USI games using the same
engine binary with each network loaded through `TAIKYOKU_NET`, run the parity
gate, and only then store/register/promote an admitted candidate:

```bash
make nnue-release NET=nets/candidate.tkn \
  NNUE_BASELINE=nets/experimental-v1.tkn NNUE_VAL_GAMES=20 NNUE_RUN=run-001
```

`nnue-release` is intentionally explicit and can take a long time. For a
non-promoting comparison, use `make nnue-admit`. The admission runner defaults
to 500 plies per game; override with `NNUE_MAX_PLIES` if needed.

### 7. Iterative loop

`training/nnue_loop.py` stitches the pieces together and can run unattended:

```text
for each generation:
  selfplay (current best network, node budget, diversity + adjudication)
  calibrate buckets from gen 0 data (only with --calibrate-first-gen)
  train.py --init <current best> --lr <warm rate>  <- newest --train-window dirs
  match_race <challenger> vs <current best>  (SPRT, same node budget)
  promote only if SPRT accepts H1
  prune generation directories older than --keep
```

```bash
# Moderate pipeline test (~130k samples): calibrate from generation 0,
# train from scratch, promote without a gate (there is no incumbent yet).
make nnue-loop LOOP_WORK=gens/test LOOP_GENS=1 LOOP_KEEP=1 \
    LOOP_GAMES=400 LOOP_WORKERS=6 LOOP_CALIBRATE=1 LOOP_BASELINE= \
    LOOP_EPOCHS=2 LOOP_NO_REGISTER=1 NET=nets/tk-test.tkn

# Second iteration (~1.3M samples): warm start from the first network and gate.
make nnue-loop LOOP_WORK=gens/1m LOOP_GENS=1 LOOP_KEEP=1 \
    LOOP_GAMES=4000 LOOP_WORKERS=6 LOOP_TRAIN_WINDOW=0 LOOP_EPOCHS=6 \
    LOOP_BASELINE=nets/tk-test.tkn \
    LOOP_SPRT_GAMES=400 LOOP_SPRT_ELO1=50 LOOP_SPRT_NODES=50000 \
    NET=nets/tk-1m.tkn
```

`make nnue-loop` uses `NNUE_BASELINE` automatically when that file exists; pass
`LOOP_BASELINE=` to force a from-scratch run. `--calibrate-first-gen` changes
the architecture hash, so it refuses to run with a baseline and must use a
fresh work directory / `--out-net`. It writes the new thresholds to
`rules/nnue_arch.json` and re-freezes `rules/nnue_buckets.lock.json`; commit
both together with the first network trained from that architecture.

Self-play defaults to a per-move node budget (`--nodes 100000`) instead of a
wall-clock limit, so a generation's data is reproducible on any machine;
`--time-ms` is the self-play fallback when `--nodes 0` is passed. The SPRT gate
uses the same node budget by default (`--sprt-nodes 0` switches it back to the
clock). Training reads the newest `--train-window` generation directories
(default 3) so the network does not forget older data after pruning, and a
warm start uses `--warm-lr` (default `5e-4`, below `train.py`'s `2e-3`)
instead of a full-size step.

The gate defaults to `--sprt-games 400 --sprt-elo1 50`. With the high draw
rate of this game, a true +50 Elo needs roughly 300 games, while +30 Elo needs
about 1000; use `--sprt-elo1 30` only with a larger `--sprt-games` (or accept
that the gate will often be inconclusive). Inconclusive (exit code 3) keeps
the incumbent and does not promote the challenger.

With the defaults above, self-play produces roughly 330 samples per game (a
measured 4,000-game run produced 1,315,366 samples at 336.9 plies/game), so
400 games ≈ 130k samples and 4000 games ≈ 1.3M. On a 6-worker machine phase 1
for 400 games took about 34 min end to end, while phase 2 for 4,000 games took
about 11 h of self-play — budget roughly double the naive linear estimate,
since machine load and time budgets vary.

The loop keeps its position in `gens/loop_state.json`, so re-running continues
where it stopped. Generation 0 has no incumbent and is promoted directly;
later generations must pass the gate (exit code 0). `match_race` exit codes
are `0` = H1 accepted, `1` = H0 accepted (rejected), `3` = inconclusive
(kept, recorded, budget exhausted). Promoted networks are copied to
`--out-net` and appended to `models/manifest.json` through
`deploy/tk_regmodel.py`.

### 8. Use the network

```rust
use std::sync::Arc;
use taikyokushogi::{Board, Network};

let net = Arc::new(Network::load("nets/tk.tkn")?);
let mut board = Board::initial();
board.set_network(Some(net));       // evaluate()/search() now use it
let result = board.search(3, 0);
board.set_network(None);            // back to the hand-crafted evaluator
```

CLI and tools:

```bash
taikyokushogi-cli --net nets/tk.tkn
# inside the REPL: setoption net nets/tk.tkn   /   setoption net none
./target/release/selfplay 100 3 0 4 200 --net nets/tk.tkn
cargo run --release --example match_race -- 200 3 3 0 6 nodes=100000 \
    netA=nets/a.tkn netB=nets/b.tkn sprt=0:50
cargo run --release --bin nnue -- info nets/tk.tkn
cargo run --release --bin nnue -- verify nets/tk.tkn
# Web server + GUI (engine panel shows Backend: nnue)
TAIKYOKU_NET=nets/tk.tkn \
  cargo run --release --features server --bin taikyokushogi-server
```

## Research toolkit

The `nnue` binary ships a research kit (`src/research/`, audit-2 roadmap) built
only on public engine APIs — nothing in it touches the search hot paths, so
research can never change how the engine plays. Every score is in engine units
(a pawn is 500, mate is ±1,000,000) from the point of view stated next to it.

| Command | Question it answers |
| --- | --- |
| `nnue multipv` | Which candidate moves exist and how far apart are they? |
| `nnue tree` | What does the shallow tree below a position look like? |
| `nnue stability` | How much do score/best move change with depth? |
| `nnue critical` | Which plies of recorded games swung the evaluation most? |
| `nnue pieces` | Which piece types actually capture which? |
| `nnue ablate` | Which search technique changes the engine's decisions? |
| `training/coverage.py` | What does the training data actually cover? |
| `training/calibration.py` | Do engine scores mean win probabilities? |

```bash
# MultiPV: static prefilter ranks the ~800 root moves, the top --max-root get
# a full-window depth-1 search each; a reference search shows what the engine
# actually plays (its root score uses aspiration windows — compare choices,
# not raw numbers).
cargo run --release --bin nnue -- multipv --net nets/tk.tkn --depth 3 --n 10

# Static-eval tree as JSON (data layer for a GUI visualizer): every node is a
# move, children are the best --branching moves, --max-nodes bounds the work.
cargo run --release --bin nnue -- tree --depth 3 --branching 3 --out tree.json

# Stability ladder: one search, every completed depth reported with Δ score
# and best-move changes. Pawn-sized swings (>500) mean horizon/tactical noise.
cargo run --release --bin nnue -- stability --net nets/tk.tkn --depth 6

# Critical positions + piece interaction matrix over a selfplay games.db
# (games are replayed from the initial position and verified against legal
# play; divergent games are skipped with a reason, never analyzed blind).
cargo run --release --bin nnue -- critical data/games.db --threshold 500
cargo run --release --bin nnue -- pieces data/games.db --csv matrix.csv

# Ablation: each technique disabled one at a time (SearchConfig switches, no
# engine changes); reports decision changes, score deltas and node cost. Use
# it to pick candidates, then run the real strength test: make version-race.
cargo run --release --bin nnue -- ablate --net nets/tk.tkn --depth 3
cargo run --release --bin nnue -- ablate --positions positions.txt   # one tsfen per line

# Dataset research (same TKD1 files the trainer reads):
python3 training/coverage.py data            # buckets, phases, piece types, gaps
python3 training/calibration.py data         # sigmoid(score/SC) vs real outcomes, ECE
```

`calibration.py` uses the same auto scale as `train.py` (median |score| → 75 %
win probability); pass `--sc` to test alternatives. An ECE ≥ 0.08 means the
scale or the labels need work — fix that before paying for GPU hours.

All of these have `make` shortcuts (`make nnue-multipv ARGS="..."`,
`make coverage ARGS="data"`, …) and unit tests in the library.

## Memory budget

The current S network is much smaller than the old HalfKP design:

| Component | Size |
| --- | --- |
| Feature transformer weights in the file (`i16`) | ~35.8 MB |
| PSQT (`i32`, 8 buckets) | ~2.2 MB |
| Dense layers + header | < 0.1 MB |
| **TKN1 file** | **~38.1 MB** |
| Float32 training state (weights + gradients + 2 Adam moments) | ~0.3 GB |
| Pilot training run | ~6 min, one CPU core, `--batch 512 --epochs 5` |

Peak memory grows with `--batch`; the default 512 is comfortable on a normal
laptop. If you hit memory limits, lower `--batch` first.

## What is verified

| Check | Where |
| --- | --- |
| Incremental accumulator == full refresh over random walks, lion/igui moves, null moves and undo | `src/eval/nnue/tests.rs` |
| White perspective is a 180° rotation; feature indices unique and in range | Rust and Python tests |
| Class map and class values equal the frozen JSON | `class_map_matches_frozen_arch` |
| Loader rejects bad magic, old versions, truncated/extended files, wrong hash, class map or thresholds | `loader_rejects_*` |
| Rust and Python compute the same architecture hash | `training/test_pipeline.py` (`NNUE_BIN=…`) |
| Float model ≈ integer reference after quantisation | `training/test_pipeline.py` |
| Rust == Python integer reference on thousands of positions | `training/parity_gate.py` |
| Label-unit gate | `training/check_label_units.py` |

## Current status

- The architecture, tools and gates are implemented and tested.
- **No strength gain has been demonstrated yet.** `nets/experimental-v1.tkn`
  was trained on 104k self-play positions: it predicts search scores slightly
  better than the hand-crafted eval (MSE 0.0077 vs 0.0081), but in 90 games at
  depth 2 it went 6–6–78 against the hand-crafted engine. See
  [`nets/README.md`](../nets/README.md).
- The next step is more and deeper data, recalibrated buckets, retraining, and
  a long SPRT (`match_race … sprt=0:50` with a node budget, e.g. `… nodes=100000`)
  before claiming any gain.

## Migrating from the old pipeline

The previous HalfKP-style pipeline (`.nnue` files, `FT_BUCKETS` hashing,
`TAIKYOKU_NNUE_PATH`, `set_use_nnue()`) has been removed. It is **not**
compatible with the current code:

- Networks are `.tkn` (TKN1 v2), not `.nnue`. The Rust loaders (`Network::load`,
  CLI, server and `nnue` tool) also accept a zstd-compressed `.tkn.zst`
  transparently; `training/tkn.py` and `export.py` still read/write raw TKN1.
- The evaluator is attached per board with `Board::set_network`, not through a
  global switch or environment variable.
- Old training samples and checkpoints cannot be reused; regenerate `TKD1`
  data with the current `selfplay` and retrain.
