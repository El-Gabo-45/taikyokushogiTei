# NNUE workflow shortcuts. Variables can be overridden: make nnue-data GAMES=800 DEPTH=3
GAMES  ?= 400
DEPTH  ?= 3
MAXMV  ?= 0
WORKERS?= 4
TIMEMS ?= 500
OPEN   ?= 8
# Tournament/benchmark shortcuts (`make tournament`, `make bench-search`).
ENGINES ?= d1:1 d2:2 d3:3
ROUNDS ?= 1
PLIES   ?= 500
# Depth for `make bench-search` (the golden gate uses depth 2).
BENCH_DEPTH ?= 4
DATA   ?= data
NET    ?= nets/tk.tkn
EPOCHS ?= 10
CHECKPOINT ?= checkpoints/latest.pt
BEST_CHECKPOINT ?= checkpoints/best.pt
PY     ?= python3
ZSTD   ?= zstd
CARGO   ?= cargo
# Extra LLVM CPU flags are opt-in so the default release build remains
# runnable on every supported x86-64 CPU.  Use one of the SIMD profiles below
# for local strength/speed testing, or override SIMD_RUSTFLAGS directly.
SIMD_RUSTFLAGS ?=
# Training device: auto (cuda -> mps -> cpu), or force cpu/cuda/mps.
DEVICE ?= auto
# CUDA wheel index used by `make nnue-gpu-setup` (override for your driver).
GPU_INDEX ?= https://download.pytorch.org/whl/cu124

NNUE_ENGINE ?= target/release/taikyokushogi-usi
NNUE_BASELINE ?= nets/experimental-v1.tkn
NNUE_VAL_GAMES ?= 10
NNUE_MAX_PLIES ?= 500
NNUE_MIN_ELO ?= 0
NNUE_RUN ?= manual

.PHONY: nnue-data nnue-gates nnue-buckets nnue-train nnue-loop nnue-export-checkpoint nnue-pack nnue-verify-pack nnue-parity nnue-bench nnue-test nnue-gpu-setup nnue-device nnue-gpu-train nnue-smoke nnue-field nnue-scope nnue-admit nnue-release

nnue-data:
	cargo run --release --bin selfplay -- $(GAMES) $(DEPTH) $(MAXMV) $(WORKERS) $(TIMEMS) --out $(DATA) --opening-plies $(OPEN)

nnue-gates:
	$(PY) training/bucket_lock.py --check
	$(PY) training/check_label_units.py $(DATA)

# Calibration is a one-time architectural decision. Existing thresholds are
# frozen; pass BUCKET_FORCE=1 to intentionally invalidate every network.
BUCKET_FORCE ?=
nnue-buckets:
	$(PY) training/calibrate_buckets.py $(DATA) --apply $(if $(BUCKET_FORCE),--force)
	cargo build --release --bin nnue --bin selfplay

# Extra train.py flags, e.g. TRAIN_ARGS="--init nets/tk.tkn --resume checkpoints/state.pt"
TRAIN_ARGS ?=
nnue-train:
	mkdir -p $(dir $(NET)) $(dir $(CHECKPOINT)) $(dir $(BEST_CHECKPOINT))
	$(PY) training/train.py $(DATA) --out $(NET) --epochs $(EPOCHS) --device $(DEVICE) --checkpoint $(CHECKPOINT) --checkpoint-best $(BEST_CHECKPOINT) $(TRAIN_ARGS)

# Iterative loop: self-play -> warm-start train -> SPRT gate -> promote.
LOOP_WORK  ?= gens
LOOP_GENS  ?= 3
LOOP_KEEP  ?= 3
LOOP_GAMES ?= 400
LOOP_DEPTH ?= 3
LOOP_EPOCHS ?= 10
LOOP_WORKERS ?= 4
LOOP_NODES ?= 100000
LOOP_TEMP  ?= 150
LOOP_ADJ_MARGIN ?= 200000
LOOP_TRAIN_WINDOW ?= 3
LOOP_WARM_LR ?= 5e-4
LOOP_SPRT_GAMES ?= 400
LOOP_SPRT_ELO1 ?= 50
# Empty = self-play node budget; 0 = wall clock; N = explicit node budget.
LOOP_SPRT_NODES ?=
# Use the published baseline automatically when it has been downloaded.
# Pass LOOP_BASELINE= to force a from-scratch run.
LOOP_BASELINE ?= $(if $(wildcard $(NNUE_BASELINE)),$(NNUE_BASELINE),)
# LOOP_CALIBRATE=1 recalibrates output buckets from generation 0 data; it
# changes the architecture hash, so combine it with LOOP_BASELINE=.
LOOP_CALIBRATE ?=
LOOP_NO_REGISTER ?=
LOOP_BALANCE ?=
nnue-loop:
	$(PY) training/nnue_loop.py \
		--generations $(LOOP_GENS) --work-dir $(LOOP_WORK) --keep $(LOOP_KEEP) \
		--games $(LOOP_GAMES) --depth $(LOOP_DEPTH) --epochs $(LOOP_EPOCHS) \
		--workers $(LOOP_WORKERS) --nodes $(LOOP_NODES) --temperature $(LOOP_TEMP) \
		--adjudicate-margin $(LOOP_ADJ_MARGIN) \
		--train-window $(LOOP_TRAIN_WINDOW) --warm-lr $(LOOP_WARM_LR) \
		--sprt-games $(LOOP_SPRT_GAMES) --sprt-elo1 $(LOOP_SPRT_ELO1) \
		$(if $(LOOP_SPRT_NODES),--sprt-nodes $(LOOP_SPRT_NODES)) \
		--out-net $(NET) --device $(DEVICE) \
		$(if $(LOOP_BASELINE),--baseline $(LOOP_BASELINE)) \
		$(if $(LOOP_CALIBRATE),--calibrate-first-gen) \
		$(if $(LOOP_NO_REGISTER),--no-register) \
		$(if $(LOOP_BALANCE),--bucket-balance)

# Re-export a saved float state_dict checkpoint as a validated TKN1 network.
nnue-export-checkpoint:
	mkdir -p $(dir $(NET))
	$(PY) training/export_checkpoint.py $(CHECKPOINT) --out $(NET)

# GPU NNUE training through burn/Wgpu (Vulkan, Metal, DX12 — any GPU).
# Build once with: cargo build --release --features gpu-wgpu --bin nnue
GPU_EPOCHS ?= 2
GPU_BATCH  ?= 512
# 0 trains on every sample; the default bounds the subset for a quick run.
GPU_SAMPLES ?= 2048
# Optional TKN1 network to warm-start from (same architecture hash).
GPU_INIT ?=
# Pass --debug to print the loss of every batch while training.
GPU_DEBUG ?=
nnue-gpu-train:
	cargo run --release --features gpu-wgpu --bin nnue -- gpu-train $(DATA) $(NET) $(GPU_EPOCHS) $(GPU_BATCH) $(GPU_SAMPLES) $(GPU_INIT) $(if $(GPU_DEBUG),--debug)

# GPU setup / detection for the PyTorch pipeline (CUDA/MPS only).
nnue-gpu-setup:
	bash scripts/setup_gpu.sh $(GPU_INDEX)

nnue-device:
	cd training && $(PY) device_info.py

# One-command smoke pipeline: small self-play run, label gate, GPU training
# and engine verification. Uses DATA=/tmp by default so it never touches the
# checked-in nets/ or training_data/.
SMOKE_DATA ?= /tmp/tk_nnue_smoke
SMOKE_NET  ?= /tmp/tk_nnue_smoke.tkn
nnue-smoke:
	mkdir -p $(SMOKE_DATA)
	cargo run --release --bin selfplay -- 20 2 200 4 200 --out $(SMOKE_DATA) --opening-plies 6 --seed 1
	$(PY) training/check_label_units.py $(SMOKE_DATA)
	cargo run --release --features gpu-wgpu --bin nnue -- gpu-train $(SMOKE_DATA) $(SMOKE_NET) 2 256 512
	cargo run --release --bin nnue -- verify $(SMOKE_NET)

nnue-pack:
	cd $(dir $(NET)) && $(ZSTD) -19 -f $(notdir $(NET)) -o $(notdir $(NET)).zst && sha256sum $(notdir $(NET)).zst > $(notdir $(NET)).zst.sha256

# Verify a packed network: checksum round-trip + engine load + NNUE parity.
nnue-verify-pack:
	cd $(dir $(NET)) && sha256sum -c $(notdir $(NET)).zst.sha256
	cargo run --release --bin nnue -- info $(NET).zst

nnue-parity:
	cargo run --release --bin nnue -- dump-positions --net $(NET) --n 2000 --seed 11 --out /tmp/tk_pos.jsonl
	cargo run --release --bin nnue -- dump-positions --net $(NET) --n 2000 --seed 12 --thin --out /tmp/tk_pos_thin.jsonl
	$(PY) training/parity_gate.py --net $(NET) --positions /tmp/tk_pos.jsonl
	$(PY) training/parity_gate.py --net $(NET) --positions /tmp/tk_pos_thin.jsonl

nnue-bench:
	cargo run --release --bin nnue -- bench $(NET)

# ── Research toolkit (audit-2) ──────────────────────────────────
# Position-based tools take ARGS verbatim, e.g.:
#   make nnue-multipv ARGS="--depth 3 --n 10 --net nets/tk.tkn"
#   make nnue-tree ARGS="--depth 3 --branching 3 --out tree.json"
#   make nnue-stability ARGS="--depth 6"
# Database tools point at a selfplay games.db, e.g.:
#   make nnue-critical ARGS="data/games.db --threshold 500"
#   make nnue-pieces ARGS="data/games.db --csv matrix.csv"
#   make nnue-ablate ARGS="--positions positions.txt --depth 3"
# Python dataset analyzers: make coverage ARGS="data" / make calibration ARGS="data"
.PHONY: nnue-multipv nnue-tree nnue-stability nnue-critical nnue-pieces nnue-ablate coverage calibration

nnue-multipv:
	cargo run --release --bin nnue -- multipv $(ARGS)

nnue-tree:
	cargo run --release --bin nnue -- tree $(ARGS)

nnue-stability:
	cargo run --release --bin nnue -- stability $(ARGS)

nnue-critical:
	cargo run --release --bin nnue -- critical $(ARGS)

nnue-pieces:
	cargo run --release --bin nnue -- pieces $(ARGS)

nnue-ablate:
	cargo run --release --bin nnue -- ablate $(ARGS)

coverage:
	$(PY) training/coverage.py $(ARGS)

calibration:
	$(PY) training/calibration.py $(ARGS)

nnue-test:
	cargo test --release --lib --tests
	cargo build --release --bin nnue
	NNUE_BIN=target/release/nnue $(PY) -m unittest training/test_pipeline.py
	$(PY) deploy/tk_selfcheck.py 'chk_tk_nnue*.py' chk_tk_admit.py chk_tk_artvault.py chk_tk_promote.py

# Deploy helpers for inspecting and testing NNUE architecture metadata.
NNUE_FIELD ?= data/nnue_field.json
nnue-field:
	$(PY) deploy/tk_nnuefield.py --out $(NNUE_FIELD)

nnue-scope:
	$(PY) deploy/tk_nnuescope.py

# Validate both networks with the Rust loader before running actual USI matches.
nnue-admit:
	$(CARGO) build --release --bin nnue --bin taikyokushogi-usi
	./target/release/nnue verify $(NET)
	./target/release/nnue verify $(NNUE_BASELINE)
	$(PY) deploy/tk_admit.py --candidate $(NNUE_ENGINE) --baseline $(NNUE_ENGINE) --candidate-net $(NET) --baseline-net $(NNUE_BASELINE) --val-games $(NNUE_VAL_GAMES) --depth $(DEPTH) --max-plies $(NNUE_MAX_PLIES) --min-elo $(NNUE_MIN_ELO)

# Promotion is reachable only after parity and head-to-head admission pass.
nnue-release: nnue-parity nnue-admit
	$(PY) deploy/tk_artvault.py store $(NET)
	$(PY) deploy/tk_regmodel.py $(NET) --run $(NNUE_RUN)
	$(PY) deploy/tk_promote.py --winner $(NET)

# ── Cross-version strength test ─────────────────────────────────
# Plays the current build against an older commit (built in a throwaway git
# worktree) and reports W/L/D, Elo CI and optional SPRT.
#   make version-race                                # vs HEAD~1
#   make version-race OLD=HEAD~5 RACE_ARGS="sprt=0:10"
#   make version-race OLD=v1.2 NET=nets/experimental-v1.tkn.zst   # with NNUE
OLD          ?= HEAD~1
RACE_GAMES   ?= 40
RACE_DEPTH   ?= 2
RACE_MOVETIME?= 2000
RACE_OPEN    ?= 6
RACE_MAXPLIES?= 300
RACE_NET     ?=
RACE_ARGS    ?=
WT           ?= target/version-race

.PHONY: version-race

version-race:
	cargo build --release --bin taikyokushogi-cli
	rm -rf $(WT) && git worktree prune
	git worktree add --detach $(WT) $(OLD)
	cd $(WT) && cargo build --release --bin taikyokushogi-cli || (git worktree remove --force $(WT); exit 1)
	cargo run --release --example version_race -- $(RACE_GAMES) $(RACE_DEPTH) $(RACE_MOVETIME) $(RACE_OPEN) $(RACE_MAXPLIES) engineA=target/release/taikyokushogi-cli engineB=$(WT)/target/release/taikyokushogi-cli $(if $(RACE_NET),netA=$(RACE_NET) netB=$(RACE_NET),) $(RACE_ARGS)
	git worktree remove --force $(WT)

# ── Elo ladder / strength report ────────────────────────────────
# Measures the engine's CURRENT strength on its self-referential depth
# ladder (depth d vs d-1, anchored at depth 1 = 0) and refreshes
# docs/STRENGTH.md (the <!-- elo-report:begin/end --> block) plus
# bench/elo.json for scripts/CI. See docs/STRENGTH.md and
# examples/elo_report.rs for the methodology.
#   make strength                              # defaults below
#   make strength STRENGTH_GAMES=100 STRENGTH_MAXDEPTH=4
STRENGTH_GAMES   ?= 40
STRENGTH_MAXDEPTH ?= 3
STRENGTH_MOVETIME?= 300
STRENGTH_MAXPLIES?= 250
STRENGTH_OPEN    ?= 8
STRENGTH_THREADS ?= 1
STRENGTH_NET     ?=

.PHONY: strength

strength:
	cargo build --release --example elo_report
	cargo run --release --example elo_report -- \
		--games $(STRENGTH_GAMES) --max-depth $(STRENGTH_MAXDEPTH) \
		--movetime $(STRENGTH_MOVETIME) --maxplies $(STRENGTH_MAXPLIES) \
		--open $(STRENGTH_OPEN) --threads $(STRENGTH_THREADS) \
		$(if $(STRENGTH_NET),--net $(STRENGTH_NET),) \
		--md docs/STRENGTH.md --json bench/elo.json

# ── Local CI mirror ─────────────────────────────────────────────
# Runs the same gates as .github/workflows/ci.yml before a push:
# toolchain sync (rustup update stable), fmt, clippy -D warnings, check,
# USI smoke, tests, web (if web/node_modules exists) and python lint
# (install Ruff with `make python-setup`; Pyright is optional). MSRV/PyO3/NNUE
# jobs stay in CI. Docker Compose configuration is checked when Docker is installed.
#   make ci-local
.PHONY: python-setup ci-local

python-setup:
	@command -v $(PY) >/dev/null 2>&1 || { echo "Python 3 is required for Python tooling setup" >&2; exit 1; }
	$(PY) -m venv .venv
	.venv/bin/python -m pip install ruff

ci-local:
	bash scripts/ci-check.sh

.PHONY: biome-check
biome-check:
	npx --no-install biome ci .

# ── deploy/ automation ─────────────────────────────────────────
# The deploy/ directory holds the operational helpers. These targets make
# them part of the normal loop instead of a folder nobody calls.
#   make deploy-check        -> every hermetic deploy self-check
#   make deploy-release-check-> Cargo/web/Tauri/lock versions agree
#   make deploy-web-check    -> built assets exist and doc links resolve
#   make deploy-report       -> host/toolchain and free-space report
.PHONY: deploy-check deploy-release-check deploy-web-check deploy-report

deploy-check:
	$(PY) deploy/tk_selfcheck.py

deploy-release-check:
	$(PY) deploy/tk_releasecheck.py

deploy-web-check:
	$(PY) deploy/tk_webassets.py
	$(PY) deploy/tk_doclinks.py

deploy-report:
	$(PY) deploy/tk_envreport.py
	$(PY) deploy/tk_diskguard.py . data

# ── Fast Rust-only verification ─────────────────────────────────
# Use on every save: fmt check, host clippy, aarch64 cross-clippy, MSRV check
# and lib/integration/doc tests. The aarch64/MSRV steps are skipped with a
# hint when the target/toolchain is not installed. `make ci-local` remains the
# heavier full CI mirror (USI smoke, web, Python, Docker).
#   make verify
#   make fmt            # rewrite formatting
#   make test           # lib + integration + doc only
MSRV           ?= 1.89
AARCH64_TARGET ?= aarch64-unknown-linux-gnu

.PHONY: verify fmt fmt-check clippy clippy-aarch64 msrv test test-lib test-tests test-doc

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

clippy:
	cargo clippy --all-targets --features server -- -D warnings

clippy-aarch64:
	cargo clippy --target $(AARCH64_TARGET) --lib --no-default-features --features cpu -- -D warnings

msrv:
	cargo +$(MSRV) check --all-targets --features server

test: test-lib test-tests test-doc

test-lib:
	cargo test --lib

test-tests:
	cargo test --tests

test-doc:
	cargo test --doc

# Deterministic search regression signature. A mismatch means the engine's
# search behaviour changed; update the golden only for intentional changes.
bench-check:
	cargo test --lib bench::tests::bench_signature_is_stable

# Print the bench (nodes + hash); depth defaults to 4 (`BENCH_DEPTH=2` for the
# fast CI signature).
bench-search:
	$(CARGO) run --release --bin taikyokushogi-cli -- bench search $(BENCH_DEPTH)

# Round-robin by default; append GAUNTLET=1 for engine-0-vs-field.
tournament:
	$(CARGO) run --release --bin taikyokushogi-cli -- tournament $(ENGINES) \
		games $(GAMES) rounds $(ROUNDS) maxplies $(PLIES) open $(OPEN) \
		$(if $(GAUNTLET),gauntlet,)

verify:
	bash scripts/verify.sh

# ── Development-loop convenience shortcuts ─────────────────────
# Everything the engine workflow needs frequently, as one-liners:
#   make check        -> fast Rust gate (fmt, clippy x2, MSRV, tests)  [same as verify]
#   make lint         -> clippy -D warnings (host)
#   make build        -> release build of the engine binaries
#   make bench        -> median/min/max stats of the benchmark tool (default microbench)
#   make bench-micro  -> stats for `microbench`
#   make bench-nnue   -> stats for the NNUE incremental eval (`nnue_speed`)
#   make bench-nps    -> stats for the full report (`bench_nps`)
#   make bench-ab     -> A/B two binaries, prints the per-metric delta
#   make qa-fast       -> format + library/integration tests
#   make qa            -> full local QA, API/CLI checks and USI contract
#   make debug-cli     -> runtime diagnostics with backtraces enabled

.PHONY: check lint build build-simd build-sse build-avx build-avx2 build-avx512 build-native pgo check-x86 bench bench-micro bench-nnue bench-nps bench-api bench-scalar bench-sse2 bench-sse3 bench-sse41 bench-sse bench-avx bench-avx2 bench-avx512 bench-native bench-check bench-search tournament qa qa-fast qa-api qa-cli debug-cli

check:
	$(MAKE) -s verify

lint:
	$(MAKE) -s clippy

build:
	$(CARGO) build --release

# ── CPU/ISA-tuned release builds ────────────────────────────────
# The engine already dispatches its hand-written SIMD kernels at runtime.
# These targets additionally let LLVM optimize the rest of the engine for a
# known CPU level.  `build` above deliberately stays portable.
#
# SSE profile: x86-64-v2 = SSE4.2 + POPCNT (about 2009+).
# AVX profile: x86-64-v2 plus AVX1.
# AVX2 profile: x86-64-v3 = AVX2 + FMA + BMI2.
# AVX-512 profile: x86-64-v4 = AVX-512F/BW/CD/DQ/VL.
# Native profile: every feature supported by the build machine; do not ship
# this binary to another machine unless its CPU is known to match.
check-x86:
	@case "$$(uname -m)" in \
		x86_64|amd64) ;; \
		*) echo "SIMD x86-64 profiles require an x86_64 host (found $$(uname -m))" >&2; exit 2 ;; \
	esac

build-simd: check-x86
	@test -n "$(SIMD_RUSTFLAGS)" || { \
		echo "usage: make build-simd SIMD_RUSTFLAGS='-C target-cpu=...'" >&2; exit 2; \
	}
	RUSTFLAGS="$(RUSTFLAGS) $(SIMD_RUSTFLAGS)" $(CARGO) build --release

build-sse:
	$(MAKE) build-simd SIMD_RUSTFLAGS="-C target-cpu=x86-64-v2"

build-avx:
	$(MAKE) build-simd SIMD_RUSTFLAGS="-C target-cpu=x86-64-v2 -C target-feature=+avx"

build-avx2:
	$(MAKE) build-simd SIMD_RUSTFLAGS="-C target-cpu=x86-64-v3"

build-avx512:
	$(MAKE) build-simd SIMD_RUSTFLAGS="-C target-cpu=x86-64-v4"

build-native:
	RUSTFLAGS="$(RUSTFLAGS) -C target-cpu=native" $(CARGO) build --release

# ── QA / diagnostics ───────────────────────────────────────────
# `qa-fast` is suitable for the edit loop; `qa` includes integration
# contracts and the CLI/API smoke checks used before publishing a build.
qa-fast: fmt-check test-lib test-tests

qa-api:
	$(CARGO) test --features server --test server_api

qa-cli:
	$(CARGO) test --bin taikyokushogi-cli

debug-cli:
	RUST_BACKTRACE=1 RPS_DEBUG=1 $(CARGO) run --bin taikyokushogi-cli -- debug runtime

qa: fmt-check clippy test qa-api qa-cli contract deploy-check

bench:
	$(MAKE) -s bench-stat

bench-micro:
	$(MAKE) -s bench-stat BENCH=microbench

bench-nnue:
	$(MAKE) -s bench-stat BENCH=nnue_speed

bench-nps:
	$(MAKE) -s bench-stat BENCH=bench_nps

bench-api:
	$(MAKE) bench-stat BENCH=server_bench BENCH_ARGS="$(API_BENCH_ITERS)"

bench-scalar:
	$(MAKE) bench-stat SIMD_FORCE=scalar

bench-sse2:
	$(MAKE) bench-stat SIMD_FORCE=sse2

bench-sse3:
	$(MAKE) bench-stat SIMD_FORCE=sse3

bench-sse41:
	$(MAKE) bench-stat SIMD_FORCE=sse4.1

# Run the same benchmark matrix against each compiler CPU profile. The
# benchmark prints the runtime-selected backend so a result is never confused
# with a build flag (for example, an AVX-capable host still dispatches AVX in
# an x86-64-v2/SSE build).
API_BENCH_ITERS ?= 20
BENCH_RUSTFLAGS ?=

bench-sse:
	$(MAKE) bench-stat BENCH_RUSTFLAGS="-C target-cpu=x86-64-v2"

bench-avx:
	$(MAKE) bench-stat BENCH_RUSTFLAGS="-C target-cpu=x86-64-v2 -C target-feature=+avx"

bench-avx2:
	@if grep -qw avx2 /proc/cpuinfo 2>/dev/null; then \
		$(MAKE) bench-stat BENCH_RUSTFLAGS="-C target-cpu=x86-64-v3"; \
	else \
		echo "SKIP: this CPU has no AVX2; use a matching host to run bench-avx2"; \
	fi

bench-avx512:
	@if grep -qw avx512f /proc/cpuinfo 2>/dev/null; then \
		$(MAKE) bench-stat BENCH_RUSTFLAGS="-C target-cpu=x86-64-v4"; \
	else \
		echo "SKIP: this CPU has no AVX-512F; use a matching host to run bench-avx512"; \
	fi

bench-native:
	$(MAKE) bench-stat BENCH_RUSTFLAGS="-C target-cpu=native"

# ── Profile-guided optimization ─────────────────────────────────
# Two-stage build: instrument, run a deterministic search workload (plus a
# net-attached search when PGO_NET or a loadable nets/experimental-v1.tkn is
# available), merge the profiles and rebuild with -Cprofile-use.  PGO changes
# code layout only, so the bench hash must stay identical.  Requires:
#   rustup component add llvm-tools-preview
#   make pgo                 # PGO_DIR=target/pgo, depths 4 and 5
#   make pgo PGO_BENCH_ARGS="3 4"
#   make pgo PGO_NET=/path/to/network.tkn   # profile the NNUE path too
PGO_DIR ?= target/pgo
PGO_BENCH_ARGS ?= 4 5

pgo:
	PGO_DIR="$(PGO_DIR)" PGO_BENCH_ARGS="$(PGO_BENCH_ARGS)" \
	PGO_NET="$(PGO_NET)" bash scripts/pgo.sh

# ── Benchmark statistics / A/B ──────────────────────────────────
# Repeat a release example and report median/min/max per metric (a single run
# can be 2x off on a busy machine), or A/B two binaries with the delta.
#   make bench-stat                                  # microbench, 9 runs
#   make bench-stat BENCH_RUNS=15 BENCH_CPU=2
#   make bench-stat BENCH=nnue_speed BENCH_ARGS="nets/experimental-v1.tkn"
#   make bench-stat BENCH=bench_nps BENCH_RUNS=5
#   make bench-ab A=/tmp/before B=target/release/examples/microbench BENCH_CPU=2
BENCH      ?= microbench
BENCH_RUNS ?= 9
BENCH_CPU  ?=
BENCH_ARGS ?=
SIMD_FORCE ?=

.PHONY: bench-stat bench-ab

bench-stat:
	RUSTFLAGS="$(RUSTFLAGS) $(BENCH_RUSTFLAGS)" SIMD_FORCE="$(SIMD_FORCE)" $(PY) scripts/bench_stat.py --example $(BENCH) --runs $(BENCH_RUNS) \
		$(if $(BENCH_CPU),--cpu $(BENCH_CPU),) \
		$(if $(BENCH_ARGS),-- $(BENCH_ARGS),)

bench-ab:
	@test -n "$(A)" -a -n "$(B)" || { \
		echo "usage: make bench-ab A=<binary> B=<binary> [BENCH_RUNS=9] [BENCH_CPU=2] [BENCH_ARGS=...]" >&2; \
		exit 2; \
	}
	$(PY) scripts/bench_stat.py --compare $(A) $(B) --runs $(BENCH_RUNS) \
		$(if $(BENCH_CPU),--cpu $(BENCH_CPU),) \
		$(if $(BENCH_ARGS),-- $(BENCH_ARGS),)

# ── Protocol contract ───────────────────────────────────────────
# Checks the `bestmove <mv> [mid <sq>] score <s> nodes <n> time <t>ms` line
# that examples/version_race.rs parses.
#   make contract
.PHONY: build-cli contract

build-cli:
	cargo build --release --bin taikyokushogi-cli

contract: build-cli
	@printf 'position startpos\ngo depth 4\nquit\n' \
		| ./target/release/taikyokushogi-cli \
		| grep -E '^bestmove '

# ── WebAssembly / GitHub Pages ──────────────────────────────────
# Browser build excludes the native server, SQLite research tools and zstd.
#   make wasm     -> web/wasm-pkg/
#   make pages    -> web/dist/ (frontend + wasm), ready to deploy
.PHONY: wasm pages tauri-init tauri-dev tauri-build tauri-linux tauri-windows tauri-macos tauri-android-init tauri-android tauri-android-arm64 tauri-android-armv7

wasm:
	bash scripts/build-wasm.sh

pages:
	bash scripts/build-pages.sh

# Native Tauri shell. The Rust engine is embedded in src-tauri and is called
# through invoke; it does not use the WASM engine. Install the CLI once with
# `cargo install tauri-cli --locked`.
tauri-icons:
	cargo tauri icon src-tauri/icons/app-icon.svg

tauri-init:
	cd src-tauri && cargo tauri info

tauri-dev:
	cargo tauri dev

tauri-build: tauri-icons
	cargo tauri build

tauri-linux: tauri-icons
	cargo tauri build --bundles deb,rpm,appimage

tauri-windows: tauri-icons
	cargo tauri build --bundles nsis,msi

tauri-macos: tauri-icons
	cargo tauri build --bundles dmg,app

tauri-android-init:
	cargo tauri android init

tauri-android: tauri-android-init tauri-icons
	cargo tauri android build --apk --split-per-abi --target aarch64 --target armv7

tauri-android-arm64: tauri-android-init tauri-icons
	cargo tauri android build --apk --target aarch64

tauri-android-armv7: tauri-android-init tauri-icons
	cargo tauri android build --apk --target armv7

# ── Java Android 4.4–6 interface (separate JNI app) ─────────────────
.PHONY: android-legacy-build android-legacy-apk
android-legacy-build:
	bash scripts/build-android-legacy.sh

android-legacy-apk: android-legacy-build
	cd android-legacy && gradle wrapper --gradle-version 8.9
	cd android-legacy && ./gradlew assembleRelease

# ── Web frontend (TypeScript) ───────────────────────────────────
# The browser GUI lives in web/ (Vite + TypeScript + vitest + eslint).
# Requirements: Node.js 20.19+ or 22.12+ (Vite 8) and npm. The package manager
# is npm (no pnpm/yarn/bun wrapper is configured).
#   make web-lint       -> eslint src
#   make web-typecheck  -> npx tsc --noEmit
#   make web-test       -> vitest run
#   make web-build      -> npm run build (tsc && vite build)
#   make web-check      -> lint + typecheck + test
.PHONY: web-build web-lint web-typecheck web-test web-check

web-build:
	cd web && npm run build

web-lint:
	cd web && npm run lint

web-typecheck:
	cd web && npx tsc --noEmit

web-test:
	cd web && npm test

web-check:
	$(MAKE) -s web-lint
	$(MAKE) -s web-typecheck
	$(MAKE) -s web-test

# Build the web frontend and start the Rust HTTP server.
#   make serve
#   make serve SERVER_ARGS=--sessions
SERVER_ARGS ?=
.PHONY: serve
serve:
	bash scripts/serve.sh $(SERVER_ARGS)

# Container workflows (local build, run, and inspection).
.PHONY: docker-config docker-build docker-update docker-up docker-down docker-logs

docker-config:
	docker compose config

docker-build:
	docker compose build

docker-update:
	docker compose build --pull

docker-up: docker-update
	docker compose up -d --no-build

docker-down:
	docker compose down

docker-logs:
	docker compose logs -f

# Open the GUI from a phone: prints a QR code + URL, no IP typing.
#   make phone          -> LAN URL (works on the same Wi-Fi)
#   make phone-tunnel   -> public HTTPS URL (cloudflared or ngrok)
.PHONY: phone phone-tunnel
phone:
	bash scripts/phone.sh lan
phone-tunnel:
	bash scripts/phone.sh tunnel

# ── Release ─────────────────────────────────────────────────────
# One-command release: CI gates -> version bump (Cargo + Cargo.lock + web in
# lockstep) -> commit -> annotated tag vX.Y.Z -> push. The tag push is what
# publishes the GitHub Release (release.yml). Aborts at the first failed
# guard, before touching anything; safe to re-run after a failed push.
#   make release VERSION=X.Y.Z
#   make release VERSION=X.Y.Z MSG="Release X.Y.Z: summary"
#   Preview without changes:  bash scripts/release.sh X.Y.Z --dry-run
VERSION ?=
MSG     ?=

.PHONY: release

release:
ifeq ($(VERSION),)
	$(error usage: make release VERSION=X.Y.Z [MSG="..."])
endif
	bash scripts/release.sh $(VERSION) $(if $(MSG),"$(MSG)",)
