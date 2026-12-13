# Taikyoku Shogi Engine

A complete engine for **Taikyoku Shogi** (大局将棋, "ultimate chess"), the largest known variant of shogi.

Developed with AI assistance in some parts of the code and documentation.

![Interface](docs/screenshots/full-view.png)

> **Play it now:** [https://el-gabo-45.github.io/taikyokushogiTei/](https://el-gabo-45.github.io/taikyokushogiTei/) — the full engine runs in the browser via WebAssembly, no server needed.

- **36 x 36** board (1,296 squares)
- **804 pieces** (402 per side)
- **209 initial piece types** with distinct movement patterns
- **92 additional promoted forms** (301 piece types in total)

| I want to… | Go to |
| --- | --- |
| Install and build the engine | [Installation](#installation) |
| Read the full rules | [docs/RULES.md](docs/RULES.md) · [PIECES.md](PIECES.md) |
| Play in the browser / use the REST API | [docs/WEB.md](docs/WEB.md) |
| Use the CLI | [docs/CLI.md](docs/CLI.md) |
| Load it into a shogi GUI (USI) | [docs/USI.md](docs/USI.md) |
| Play on taikyoku-shogi.github.io (ATSI v0) | [docs/ATSI.md](docs/ATSI.md) |
| Benchmark it / measure strength | [docs/BENCHMARKS.md](docs/BENCHMARKS.md) · latest recorded Elo report: [docs/STRENGTH.md](docs/STRENGTH.md) |
| Debug evals, NNUE and search | [docs/CLI.md](docs/CLI.md#debugging) · [docs/NNUE.md](docs/NNUE.md) |
| Use it as a Rust crate | [docs/LIBRARY.md](docs/LIBRARY.md) |
| Compile the engine to WebAssembly / GitHub Pages | [docs/WASM.md](docs/WASM.md) |
| Build the native desktop/Android app with Tauri | [docs/TAURI.md](docs/TAURI.md) |
| Understand the codebase | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · [docs/MODULE_GUIDE.md](docs/MODULE_GUIDE.md) |
| Work on the NNUE evaluator | [docs/NNUE.md](docs/NNUE.md) |
| Compare tooling with Stockfish | [docs/STOCKFISH_TOOLS.md](docs/STOCKFISH_TOOLS.md) |
| Web diagnostics panel | press **D** in the GUI (logs, auto-refresh, search telemetry chart) |
| Train NNUE on a GPU | [docs/NNUE.md](docs/NNUE.md#training-on-a-gpu) · `make nnue-gpu-setup` |

## Installation

### Requirements

- A recent stable **Rust toolchain** (edition 2024). **Cargo 1.89+** is
  required because `Cargo.lock` is written in version 4 format.
  Install Rust via [rustup](https://rustup.rs/) if you don't have it.
- **Node.js + npm** to build the `web/` frontend (TypeScript + Vite). The
  server serves `web/dist`, so run `cd web && npm install && npm run build`
  after cloning. Releases and the Docker image ship a freshly built frontend.
- **Python 3.11+** for the optional NNUE training pipeline in `training/` and
  local Python linting. `make python-setup` installs Ruff into an ignored
  `.venv/`; Python is not needed to build the Rust engine.
- **Docker Engine + Compose v2** only if you want to run the container image.

### 32-bit desktop support

Prebuilt PC releases include Rust-supported i686 builds for Linux GNU and
Windows MSVC. Other 32-bit platforms are not claimed. Android ARMv7 is a
separate build and has its own JNI wrapper for Android 4.4–6.
The i686 PC builds exploit SSE2, SSE3 and SSE4.1 when available, but do not add
AVX/AVX2/AVX-512, which are 64-bit x86 paths. ARMv7 currently uses portable
code; explicit NEON kernels are available for AArch64. Support builds report
AES, SHA, CRC32, BMI1/2, FMA and ARM SVE/SVE2/SME/SME-FP16 detection when
the runtime exposes those features. SVE/SME are reported, not treated as
working kernels until stable intrinsics exist for them.

## Development dependencies

The repository root requires Node.js 22+ and npm only for the JavaScript
toolchain. Install it with `npm ci`; [Biome](https://biomejs.dev/) 2.6.9
provides JS/TS/JSON formatting and linting:

```bash
npm run biome:check
npm run biome:write
```

### Docker Compose

From the repository root, build and start the app locally:

```bash
make docker-up
# open http://localhost:8000
make docker-logs
make docker-down
```

Compose binds to localhost by default and enables per-visitor sessions. The
same Dockerfile is built in CI; release tags publish
`ghcr.io/el-gabo-45/taikyokushogitei:<version>` and `:latest`. To run a
published image instead of building locally, pull the desired tag and start
with `--no-build`. The first GHCR package may be private; authenticate with
`docker login ghcr.io` or change the package visibility in GitHub Packages.
See [docs/WEB.md](docs/WEB.md#docker) for LAN/public deployment settings.

### Android compatibility

The Tauri Android build uses Android 7/API 24 or newer. A separate Java
interface supports Android 4.4/API 19 through Android 6/API 23: it is a real
native Android UI (Canvas board + native widgets) that calls the same Rust
engine through JNI, with the same board, panels, controls and game features as
the web build:

```bash
make android-legacy-apk
```

It creates five APKs with Android-version-specific minimum SDK and ABI:

- Android 4.4: ARMv7 (32-bit)
- Android 5: ARMv7 (32-bit) and ARM64 (64-bit)
- Android 6: ARMv7 (32-bit) and ARM64 (64-bit)

Android 4.4 has no installable 64-bit ARM target; Android did not support
ARM64 apps until Android 5.0/API 21. GitHub Releases publish all five APKs.
Full setup is documented in [docs/TAURI.md](docs/TAURI.md).

### Prebuilt binaries

A pushed `v*` tag is built automatically by `.github/workflows/release.yml` on
native runners and published on the repository's GitHub Releases page. Use
The current engine release is `6.2.1`. Use `make release VERSION=X.Y.Z` with
the next valid version. The guarded flow checks the
version and working tree, runs local CI, updates version files, commits and
tags, pushes the branch, then publishes the tag after remote CI passes (when
`gh` is available). Avoid pushing a tag manually when you want those release
checks. Android legacy derives the APK version and the version shown in its
interface from the bumped root `Cargo.toml`, keeping all five APK variants in
sync. The workflow builds packages for Linux x86_64 (glibc, a fully static
musl build, and two glibc builds tuned for newer CPUs), Windows x86_64
(`.zip`) and macOS (Apple Silicon + Intel).
Release asset filenames start with the operating system (`linux-`, `windows-`,
`macos-` or `android-`) so downloads are grouped together by platform.

On Linux x86_64 the baseline `-gnu`/`-musl` archives stay the portable default
for old CPUs. Extra tuned archives are published alongside them:

| Archive suffix | Minimum CPU level | Build flags |
| --- | --- | --- |
| `-gnu-avx` | AVX1 + SSE4.2 + POPCNT (Sandy/Ivy Bridge, Bulldozer) | `-C target-cpu=x86-64-v2 -C target-feature=+avx` |
| `-gnu-v2` | SSE4.2 + POPCNT (~2009+) | `-C target-cpu=x86-64-v2` |
| `-gnu-v3` | AVX2 + FMA + BMI2 (Haswell / Excavator+) | `-C target-cpu=x86-64-v3` |
| `-gnu-v4` | AVX-512 F/BW/CD/DQ/VL (Skylake-X+) | `-C target-cpu=x86-64-v4` |
| `-musl-v2` | SSE4.2 + POPCNT, fully static | `-C target-cpu=x86-64-v2` |
| `-musl-v3` | AVX2 + FMA + BMI2, fully static | `-C target-cpu=x86-64-v3` |
| `-musl-v4` | AVX-512 F/BW/CD/DQ/VL, fully static | `-C target-cpu=x86-64-v4` |

Pick one only if your CPU supports that level; they are faster across the
whole engine, not just NNUE. The baseline binaries still use runtime
AVX-512/AVX2/AVX dispatch for NNUE, occupancy `and`/`and_new`, and
`vpopcntq`/POPCNT popcounts when the CPU has them (the `-gnu-avx` archive
covers the AVX1 gap before AVX2). To build a tuned binary locally:

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --features server
```

Each platform ships **three package
variants**, all containing the six binaries (`taikyokushogi-server`,
`taikyokushogi-cli`, `taikyokushogi-usi`, `nnue`, `debug-cli`, `selfplay`)
plus `docs/`, `PIECES.md` and the license files:

The ATSI adapter (`taikyokushogi-atsi`) is available when built from source;
it is not currently included in the release archives.

| Variant | Web frontend | Server game state |
| --- | --- | --- |
| `-full` | ✅ `web/dist/` | shared board (one game per process) |
| `-engine` | — | shared board |
| `-monolithic` | ✅ `web/dist/` | **per-session**: every visitor gets an isolated game (bundled `start-server-monolithic` launchers run `taikyokushogi-server --sessions`) |

The workflow can also be run manually ("Run workflow") to build archives
without creating a release.

### Build

```bash
git clone https://github.com/El-Gabo-45/taikyokushogiTei.git
cd taikyokushogiTei

# Engine, CLI, USI front-end, self-play and NNUE tools, in release mode
cargo build --release

# The HTTP server lives behind the `server` feature:
cargo build --release --features server --bin taikyokushogi-server
```

NNUE needs **no feature flag**: the evaluator is always compiled and a
network is attached to a board at runtime (`board.set_network(Some(net))`).
Optional features are described under [Cargo Features](#cargo-features) —
note that the Rust GPU features currently have no consuming code. **Training**
(the Python pipeline, not the Rust engine) uses CUDA or Apple MPS when
available: `make nnue-gpu-setup`, `make nnue-device`,
`make nnue-train DEVICE=auto`. See [docs/NNUE.md](docs/NNUE.md#training-on-a-gpu).

**Python bindings (optional):** the `python` Cargo feature
(`python = ["dep:pyo3"]`) compiles the PyO3 extension module:

```bash
pip install maturin
maturin build --release --features python
```

The root `pyproject.toml` declares the maturin build backend, so
`pip install .` produces the same wheel.

**Web frontend (required for the GUI):** `web/dist/` is generated by Vite and
ignored by git. Build it once after cloning; `make serve` rebuilds it too.
Rebuild it after modifying `web/src/`:

```bash
cd web && npm install && npm run build && cd ..
```

**Start the server** with Make (it rebuilds the frontend first):

```bash
make serve                  # opens http://127.0.0.1:8000
make serve SERVER_ARGS=--sessions  # isolated game per visitor
```

`cargo build` only compiles the executable; it does not start the server.
`make serve` rebuilds `web/dist` and runs the HTTP server. The frontend build
requires the web dependencies installed (`cd web && npm ci`).

## Rules in brief

- Capture **all** of the opponent's royal pieces (King + Crown Prince). Unlike standard shogi there is **no check or checkmate** — you may move your King into danger.
- One piece moves per turn; captured pieces are removed permanently (no drops). Black moves first.
- Promotion zone = the 11 ranks on the opponent's side; promotion is optional (mandatory for forward-only pieces on the farthest rank) and permanent.
- Six piece types can **range-capture**: fly along a line capturing every piece of strictly lower rank up to their landing square. **Igui** = capture a neighbouring piece without moving (`c5c5`).
- Draw after **500 consecutive full moves** without capture or promotion (and when both sides lose all royals in the same exchange).
- Full rules, the rank tiers and the engine-implementation notes: **[docs/RULES.md](docs/RULES.md)** · per-piece movement reference: **[PIECES.md](PIECES.md)**.

## Ways to use the engine

### Web GUI

```bash
cargo run --release --features server --bin taikyokushogi-server
# open http://localhost:8000
```

By default every visitor shares one board (local use). Start it with
`--sessions` (or `TAIKYOKU_SESSIONS=1`) to give every visitor an **isolated
game** instead — per-session state, no shared board. Id-less `/api/*`
requests get a fresh session by default (`TAIKYOKU_ANON=auto`), never the
shared board.

Game modes (human/human/AI), piece index and inspector, analysis mode, TSFEN panel,
material chart, JSON/PGN game export. Feature list, the
full REST API reference, the session mode details and the safety limits
(128 KiB request-body cap, max 4 concurrent searches with 429 + `Retry-After`,
security/cache headers, gzip, request IDs, liveness/readiness probes, graceful
shutdown, session-id/CORS validation, cached piece database, clamped search
bounds). Every request is auto-logged with a correlation id to stderr, a ring
buffer (`/api/logs`) and an optional JSONL file (`TAIKYOKU_LOG_FILE`):
**[docs/WEB.md](docs/WEB.md)**.

### CLI (`taikyokushogi-cli`)

Interactive REPL + one-shot argv commands: search, TSFEN positions, perft,
eval, save/load games, self-play, and Elo/SPRT/tournament strength measurement
(`match` / `sprt` / `tournament`). Node-limited search (`go nodes N`) makes
regression games and difficulty levels reproducible.

```bash
./target/release/taikyokushogi-cli --threads 4 --go   # -> bestmove <mv> score  nodes <n>
```

Full flag + command reference and the ELO/SPRT guide:
**[docs/CLI.md](docs/CLI.md)**.

### USI (`taikyokushogi-usi`)

USI (Universal Shogi Interface) front-end so the engine can be registered
in shogi GUIs (ShogiGUI, ShogiHome, Tama, …) and driven by USI harnesses:
TSFEN positions, engine coordinate notation, full clock support
(`wtime`/`btime`/`winc`/`byoyomi`/`movetime`), `stop`/`ponder`,
`MultiPV` and a `SkillLevel` difficulty preset.

```bash
cargo build --release --bin taikyokushogi-usi
```

Session example, Taikyoku USI profile, `go` parameters and options:
**[docs/USI.md](docs/USI.md)**.

### Rust crate / Python bindings

```rust
let mv = taikyokushogi::Board::initial().search_threads(3, 5000, 4).best_move;
```

The crate is also a Python extension module (build with maturin, see
[Installation](#installation)). Full API tour and the module map:
**[docs/LIBRARY.md](docs/LIBRARY.md)**.

### Command-line tools

| Binary | Purpose |
| --- | --- |
| `taikyokushogi-server` | HTTP server + web GUI (REST API in `src/server/`; build with `--features server`; `--sessions` gives each visitor an isolated game) |
| `taikyokushogi-cli` | Full user-facing CLI: REPL + argv flags |
| `taikyokushogi-usi` | USI protocol engine for shogi GUIs / test harnesses |
| `nnue` | NNUE tool: classes, gen-classes, info, verify, random-net, export, gpu, gpu-train, dump-positions, `explain` (forward-pass breakdown), bench, multipv, tree, stability, critical, pieces, ablate (full set printed by the binary with no args) |
| `debug-cli` | Minimal CLI search harness: best move, score, nodes, time |
| `selfplay` | Self-play training-data generator for the NNUE pipeline |

## Performance

Single-threaded release build — headline numbers. Full table, methodology,
the search-technique list and the examples catalog:
**[docs/BENCHMARKS.md](docs/BENCHMARKS.md)**.

All benchmark numbers in this README and in `docs/BENCHMARKS.md` were
measured on the development machine: an **Intel Xeon E3-1230 V2
(4c/8t) with 16 GB of RAM**, Linux, release build, single-threaded.

| Metric | Value |
| --- | --- |
| Legal moves from the initial position | 512 |
| Move generation (`legal_moves`) | ~17 µs (initial), ~15.3 µs (midgame) |
| Static evaluation (`evaluate`) | ~0.05 µs/call |
| `apply` + `undo` round trip | ~0.06 µs/call |
| Perft(2) | 261,150 nodes @ ~10.4 M nodes/s |
| Search — depth 1 / 3 / 5 | ~34 ms / ~152 ms / ~3.01 s |
| Current playing strength | see **[docs/STRENGTH.md](docs/STRENGTH.md)** (self-referential Elo depth ladder, refreshed by `make strength`) |

Lazy SMP is **opt-in** (`--threads` / `setoption threads` / `search_threads`,
1–64 workers sharing one lock-free transposition table); results with
`threads > 1` are not bit-reproducible.

## Neural Evaluation (NNUE)

An optional neural evaluator (architecture "S": piece-class × square
features, no king anchor) replaces the hand-crafted score at runtime — no
feature flag needed. Attach with `board.set_network(Some(net))`; the CLI
takes `--net PATH` and `TAIKYOKU_NET` serves the web server and the USI
front-end. **No strength gain has been demonstrated yet** — the
architecture, TKN1 format, training pipeline and quality gates are
documented in **[docs/NNUE.md](docs/NNUE.md)**. The network files are a
separate work licensed under ODbL 1.0
([nets/README.md](nets/README.md)).

For debugging and research there are Stockfish-style introspection tools:
`nnue explain <net> [--tsfen FEN] [--plies N] [--seed S]` prints every
intermediate of the forward pass (bucket, accumulator statistics, PSQT
term, dense output, incremental-vs-refresh parity), the CLI's
`debug nnue` does the same for the attached position, and the library
exposes `taikyokushogi::nnue::explain(&board)` — see
[docs/NNUE.md](docs/NNUE.md#debugging-a-network).
The `debug-cli` binary includes the full engine CLI plus deeper `debug analyze`,
`debug position` and `debug move` reports; see [docs/CLI.md](docs/CLI.md#debugging).

## Project structure

| Path | Contents |
| --- | --- |
| `src/` | Engine library (`lib.rs`) + binaries: server, CLI, USI, selfplay, nnue, debug-cli |
| `tests/` | Integration suites: `smoke.rs` (engine), `server_api.rs` (HTTP router) |
| `examples/` | Benchmarks and tooling ([examples/README.md](examples/README.md)) |
| `docs/` | Architecture, module guide, rules, per-interface docs, NNUE |
| `web/` | TypeScript + Vite frontend (served by the Rust server) |
| `training/` | NNUE PyTorch pipeline |
| `rules/` | `nnue_arch.json` — NNUE architecture spec (Rust ↔ Python source of truth) |
| `nets/` | NNUE network files + ODbL license |
| `training_data/` | Generated self-play `.bin` samples + `games.db` |

`cargo test` runs the in-crate correctness suite
(`src/correctness_tests.rs`), per-module unit tests, doc-tests and the two
integration suites in `tests/` (`smoke.rs` needs plain `cargo test`,
`server_api.rs` needs `--features server`). The release profile sets
`panic = "abort"` — that only affects release binaries; tests always build
with the `test` profile.

## Code quality gates

CI runs the Rust, web and Python checks in `.github/workflows/ci.yml`.
`make ci-local` runs the local mirror; run `make python-setup` first to enable
Ruff. Local Pyright runs only when its training dependencies are installed.

**Deploy automation** — `deploy/` is part of the release and quality gates:
`make deploy-check` runs all hermetic tool self-checks,
`make deploy-release-check` verifies release manifest versions,
`make deploy-web-check` validates built assets and documentation links, and
`make deploy-report` reports host/toolchain state and free disk space. Full
details are in [deploy/README.md](deploy/README.md).

**Clippy** — `cargo clippy --all-targets --features server -- -D warnings` is
a hard CI gate. Lint thresholds are customised in **`clippy.toml`** (cognitive complexity,
max lines per file, max arguments, type complexity, boolean params/fields).
See [docs/ARCHITECTURE.md#code-quality-gates](docs/ARCHITECTURE.md#code-quality-gates)
for the full table.

**Fast local gate** — `make check` (or `make verify`) runs the Rust-only subset
you need during development: `fmt --check`, host clippy, aarch64 cross-clippy,
MSRV check and the lib/integration/doc tests via **`scripts/verify.sh`**; the
aarch64 and MSRV steps skip with a hint when those toolchains are missing.

**Web frontend gate** — `make web-check` runs the TypeScript side of the local
gate (`web`: ESLint, `tsc --noEmit` and the Vitest suite via `npm run lint`,
`npx tsc --noEmit`, `npm test`). The frontend has **no dedicated formatter**
beyond that toolchain (no prettier is configured).

**Mutation testing (optional, manual)** — if `cargo-mutants` is installed,
`cargo mutants` generates small syntactic mutations and runs tests against
them. This is not a CI gate. Results go to the ignored `mutants.out/` directory;
`missed.txt` lists surviving mutants that may point to test gaps.

Full repository tree: **[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)** ·
module-by-module developer's guide:
**[docs/MODULE_GUIDE.md](docs/MODULE_GUIDE.md)**.

## Cargo Features

- Default features are `cpu`, `server`, `research-db` and `net-zstd`.
- `cpu` — the pure-CPU build (no alternative backend is compiled in today;
  the flag is a namespace for future ones).
- `server` — Axum HTTP server and web GUI, enabled by default so plain
  `cargo run` starts the server.
- `research-db` — SQLite-backed self-play/research tools, enabled by default;
  the `selfplay` binary requires it.
- `net-zstd` — support for compressed `.tkn.zst` networks, enabled by default.
- `wasm` — WebAssembly bindings for `wasm32-unknown-unknown`; build without
  native defaults, as `scripts/build-wasm.sh` does.
- `gpu-detect` — builds `src/gpu.rs`, which enumerates **all** graphics
  adapters through `wgpu`/WebGPU: Vulkan (AMD/Intel/NVIDIA), Metal, DirectX 12
  and OpenGL — not just CUDA/ROCm devices. Exposed through `/api/gpu`, the
  diagnostics panel and `nnue gpu`.
- `gpu-cuda`, `gpu-metal`, `gpu-wgpu`, `gpu-vulkan` — enable the optional
  `burn` backends for future Rust-side compute; all of them also enable
  `gpu-detect`. They do not change the evaluator or the search today.
- `python` — enables the optional `pyo3` dependency and compiles the Python
  extension module (`src/python.rs` is gated on `cfg(feature = "python")`).
  Build it with maturin: `maturin build --release --features python`
  (see the build section above).

## Credits and copyright

This project started as a fork of **[taikyokushogi](https://github.com/jh85/taikyokushogi)** by **[jh85](https://github.com/jh85)**. I decided to continue it independently because I wanted to make different changes to the code. I'm grateful to the original creator and encourage readers to check out the original project.

The code this project derives from was MIT-licensed by its author; that
original permission notice is preserved verbatim in
[LICENSES/MIT-ORIGINAL.txt](LICENSES/MIT-ORIGINAL.txt). The engine source in
this repository is distributed under the [GNU General Public License v3.0
or later](LICENSE). The NNUE network files and the data they encode are a
separate work distributed under the [Open Database License (ODbL)
1.0](nets/LICENSE-ODbL.md). We thank the original author for his excellent
work on the optimization and logic of the 36×36 board in Rust.

The web frontend's piece index and movement diagrams are inspired by the
MIT-licensed **[taikyoku-shogi.github.io](https://github.com/taikyoku-shogi/taikyoku-shogi.github.io)**
project; its piece reference also supplied the kanji for the promoted forms.
Thanks to its authors for making that work available.

## References

- [Taikyoku shogi — Wikipedia](https://en.wikipedia.org/wiki/Taikyoku_shogi)
