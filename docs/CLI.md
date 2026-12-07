# CLI — `taikyokushogi-cli`

Full user-facing CLI (not just a debug harness): interactive REPL plus
one-shot argv commands.

```bash
cargo build --release --bin taikyokushogi-cli
./target/release/taikyokushogi-cli                 # interactive REPL
./target/release/taikyokushogi-cli perft 2         # one-shot commands (`&&` chains)
./target/release/taikyokushogi-cli --help          # full flag reference
./target/release/taikyokushogi-cli --version       # engine version
```

The session keeps **one persistent searcher**: the transposition table and the
ordering heuristics stay warm between moves (the same design as the USI
front-end), and `clear` resets them explicitly. `TAIKYOKU_NET` supplies the
default NNUE network, exactly as in the server and USI front-ends.

## Command-line flags (non-interactive)

```text
taikyokushogi-cli [OPTIONS] [COMMANDS...]

  -d, --depth <N>        default search depth in plies (default 3)
  -t, --movetime <MS>    time budget per move in ms (0 = none)
  -j, --threads <N>      Lazy SMP workers, 1..=64 (default 1)
      --hash <MiB>       transposition table size in MiB
      --net <FILE>       NNUE network (raw .tkn or zstd-compressed .tkn.zst);
                         `TAIKYOKU_NET` is the default, `none` disables it
  -p, --position <TSFEN> start from this position (`startpos` = initial board;
                         quote a TSFEN so it arrives as one argument)
      --config <NAME>    search preset: production (default), minimal, classic
      --go               run one search, print `bestmove ...`, exit
      --perft <N>        print perft(N) for the position, exit
  -h, --help             show this help
  -V, --version          print engine version and exit
```

`--threads` is honoured by `go`, engine turns (`play`), `analysis` and
`debug search`; `--hash`/`setoption hash` resize the session searcher's table
and `hashfull` reports its occupancy. The `--no-<technique>` toggles
(`--no-tt`, `--no-lmr`, …) can be combined with any preset for ablation runs.
The adaptive default is 32 MiB on i686/ARMv7, 64 MiB on Android ARM64, or
memory-budgeted up to 256 MiB on desktop. Set `TAIKYOKU_HASH_MB` to force a
valid value; platform ceilings still apply.

Remaining arguments are interactive commands and `&&` chains them; with no
arguments the CLI reads commands from stdin (REPL). Examples:

```bash
# Search the start position with 4 Lazy-SMP workers and exit
./target/release/taikyokushogi-cli --threads 4 --go
# -> bestmove <mv> score <s> nodes <n> time <ms>ms

# Load a position, then search deeper from the REPL
./target/release/taikyokushogi-cli --threads 4 "position <tsfen>" && go depth 6

# A/B an NNUE network against the hand-crafted evaluator (side A vs side B)
./target/release/taikyokushogi-cli match 100 3 3 netA nets/experimental-v1.tkn.zst movetime 200
```

## Commands (REPL or one-shot)

| Command | Description |
| --------- | ------------- |
| `new`, `startpos`, `usinewgame` | reset to the initial position (clears the TT and history) |
| `position <tsfen\|startpos> [moves <mv>...]` | load a TSFEN and optionally replay moves (USI-compatible suffix) |
| `board`, `d`, `display`, `status`, `fen`, `tsfen` | show board, status line, or TSFEN |
| `legal [<square>]` | list legal moves (captures shown by abbreviation, igui marked) |
| `move <mv>` | apply a move (`f19f20`, `f19-f20`, `f19f20+`, `c5=c5`, `19,17-20,17`) |
| `undo [N]`, `history`, `moves` | take back N plies / list the session's moves |
| `go [depth N \| movetime MS \| nodes N \| threads N \| multipv N] [searchmoves <mv>...]` | search and print the best move (does not apply it); `nodes` is an exact reproducible budget, `searchmoves` restricts the root, `multipv` prints the top candidates after the result |
| `root [N]`, `analysis [N]`, `hint` | show the last root candidates / search and show top N / alias of `go` |
| `play <black\|white\|both>`, `stop` | engine plays a side automatically |
| `eval` | static evaluation from the active backend |
| `perft <N>`, `perft divide <N>` | node count, or a per-root-move breakdown (Stockfish style) |
| `piece <abbrev>`, `pieces [filter]`, `piece-features` | piece database (value/promotion/movement/flags), list all 301 types, JSON metadata |
| `bench`, `bench search [D]` | micro-benchmarks, and the deterministic regression bench |
| `hashfull`, `tt` | transposition-table size and occupancy |
| `clear`, `clear-hash` | reset TT, killers, history and root cache |
| `preset <production\|minimal\|classic>` | switch the search technique set at runtime |
| `debug eval` | evaluation breakdown: active backend + full hand-crafted decomposition (material / family / zones / royal-center / king-safety / per-piece), cross-checked against the engine score |
| `debug nnue` | NNUE forward-pass breakdown of the current position (bucket, accumulator stats, PSQT, dense, incremental==refresh parity) — needs a network attached (`setoption net`) |
| `debug position` | position counters, material, legal-move classes, backend and TSFEN |
| `debug move <move> [D]` | move metadata/evaluation delta and a search of the resulting position |
| `debug search [D]` | per-iteration deepening trace and top root candidates |
| `debug analyze [D]` | combined position, evaluation, optional NNUE, and search report |
| `debug runtime` | safe build, target and runtime CPU/SIMD diagnostics for bug reports and QA |
| `simd` | short form of `debug runtime`, including compiled versus detected SIMD features |
| `save <file.json>` / `load <file.json>` | save/load a game (TSFEN + move list) |
| `selfplay [G D PLIES MS] [threadsA N] [threadsB N] [netA F] [netB F] [movetimeA MS] [movetimeB MS] [open K] [seed S]` | engine-vs-engine games (per-side Lazy-SMP workers, time budgets and networks); the standalone `selfplay` binary also takes `--nodes`, the `--adjudicate*` family, `--diversity-plies/--top-k/--temperature`, `--no-dedup` and `--filter-tactical` |
| `match <G> <dA> <dB> [movetime MS] [maxplies N] [threadsA N] [threadsB N] [open K] [seed S] [netA F] [netB F] [movetimeA MS] [movetimeB MS]` | match between two configs + **Elo estimate** |
| `sprt <elo0> <elo1> [G] [dA] [dB] [MS] [threadsA N] [threadsB N] [open K] [seed S] [netA F] [netB F]` | SPRT test between two configs |
| `tournament <name:depth[:ms]> ... [games N] [rounds N] [maxplies N] [open K] [seed S] [gauntlet]` | round-robin (or `gauntlet`: engine 0 vs the field) tournament with sorted standings |
| `setoption depth <N> \| movetime <MS> \| threads <N> \| hash <MiB> \| net <path\|none> \| config <preset>` | engine options |
| `compiler` | Stockfish-style build banner: version, commit, date, rustc, target |
| `export_net <file.tkn>` | save the attached NNUE network as raw TKN1 (needs `--net`/`setoption net`) |
| `about`, `help`, `version`, `quit` | info, help, engine version, exit |

Notes on behavior (so the docs match the engine):

- Defaults: `depth = 3`, `movetime = 0` (no limit), `threads = 1`
  (single-threaded), hash table size is the crate default until you set
  `--hash`/`setoption hash`.
- `threads` is clamped to `1..=64` (`search::MAX_THREADS`); values below 1
  or unparseable values are rejected with an error/warning and leave the
  previous setting untouched. The persistent searcher means the TT survives
  `position` (a match harness reuses it) but `new`/`usinewgame` clears it.
- `position` replaces the session history with the moves it replayed; the
  network stays attached across `new`, `position`, `load`, `go` and `eval`.
- In `selfplay`/`match`/`sprt`, the keyword arguments (`movetime`,
  `movetimeA`, `movetimeB`, `maxplies`, `threadsA`, `threadsB`, `net`,
  `netA`, `netB`, `open`, `seed`) are case-insensitive and come **after**
  the positional arguments; a bad value warns and keeps the
  previous/default value. `movetime` applies to **both** sides; the per-side
  variants override it. `net` sets both sides, `netA`/`netB` one side each
  (a load failure warns and falls back to hand-crafted).
- `open K` plays `K` uniformly random legal moves before the engines take
  over (0 = default, the old deterministic initial position); `seed S`
  seeds the opening randomizer so a match is reproducible while its games
  still diverge.

## Debugging

`debug` is the Stockfish-style introspection group — for engine
development, not for playing:

```bash
./target/release/taikyokushogi-cli "debug eval"      # eval breakdown + cross-check
./target/release/taikyokushogi-cli --net nets/experimental-v1.tkn.zst "debug nnue"
./target/release/taikyokushogi-cli "debug search 4"  # deepening trace
./target/release/debug-cli --position startpos "debug analyze 3"
./target/release/debug-cli --position startpos "debug move e34A12 4"
./target/release/taikyokushogi-cli "debug runtime"    # CPU/SIMD diagnostics
./target/release/taikyokushogi-cli simd                # compact SIMD diagnostic
```

- **`debug eval`** prints the active evaluation backend and a full
  decomposition of the hand-crafted score (material, family weights,
  zones, royal-center penalty, king safety, per-piece counts). It
  cross-checks the decomposition against the engine's own score and
  prints `✓` / `MISMATCH` — a mismatch means an incremental-update bug.
- **`debug nnue`** prints the NNUE forward pass for the current position:
  selected bucket, accumulator statistics per perspective (min/max/mean/
  clipped counts), PSQT term, dense output and the incremental-vs-refresh
  parity check (a mismatch there means an apply/undo bookkeeping bug).
  Without a network attached it explains how to attach one.
- **`debug search [depth]`** runs one search with the session's worker
  count (`--threads` / `setoption threads`) and prints one line per
  completed deepening iteration, then the best root candidates with scores.
  This is useful to watch aspiration windows, time management and how the
  best move stabilizes.
- **`debug position`** reports side-to-move, piece counts, legal-move classes
  (captures, promotions, igui and range captures), evaluation backend,
  repetition/no-progress counters and a copyable TSFEN.
- **`debug move <move> [depth]`** validates a move, prints its special move
  metadata (promotion, capture, igui, range/mid-capture), compares the
  evaluation before and after from the mover's perspective, and searches the
  resulting position for the opponent's best reply.
- **`debug analyze [depth]`** combines the position report, evaluator
  decomposition, NNUE explanation when a network is attached, and the
  iterative search report.
- **`bench search [depth]`** is the regression bench: 4 fixed positions
  (`src/bench_data.rs` — start position + 3 seeded-walk midgames), depths
  `1..=D`, untimed, single-threaded. Node counts and the final
  `bench hash <hex>` are bit-reproducible across machines; if that line
  changes between two commits, the engine's *behaviour* changed. Never
  edit the bench positions in place. `src/bench.rs` stores the expected
  hash (`GOLDEN_HASH`, checked by `cargo test --lib bench::` and CI), and
  `make bench-check` runs that gate directly.

## ELO measurement

Strength changes are measured with the built-in `elo` module
(`taikyokushogi::elo`), which the CLI exposes through the `match` and `sprt`
commands:

- **`match 20 2 3`** — plays 20 games alternating colors between a depth-2 and
  a depth-3 configuration, then prints W/D/L and the Elo difference with a
  95% confidence interval.
- **`sprt 0 10 100 2 3`** — runs a sequential probability ratio test with
  H0 ≤ 0 Elo vs H1 ≥ 10 Elo (α = β = 0.05), stopping as soon as the result
  is statistically decided.
- **`tournament d1:1 d2:2 d3:3 games 4 rounds 2 open 6`** — round-robin
  between three configs (`name:depth[:movetime_ms]`); prints sorted
  standings (W/D/L, score, implied Elo). Add `gauntlet` to play only
  engine 0 against each of the others.

Both commands accept keyword overrides **after** the positional arguments
(case-insensitive; a bad value warns and keeps the previous value):
`movetime MS` (per-move budget, applied to both sides), `movetimeA MS` /
`movetimeB MS` (override it per side), `maxplies N` (ply cap; games hitting
it count as draws; the default is 500 and `0` means unlimited),
`threadsA N` / `threadsB N` (Lazy-SMP workers per side,
1..=64), `net FILE` (both sides), `netA FILE` / `netB FILE` (one side each;
`none` = hand-crafted), `open K` (random opening plies) and `seed S`
(opening randomizer seed). That makes the SMP-vs-single-thread A/B test a
one-liner, and the same keywords measure NNUE against the hand-crafted
evaluator:

```bash
# Same depth (3) and same time budget (300 ms/move) for both sides:
# side A with 4 Lazy-SMP workers vs side B single-threaded
./target/release/taikyokushogi-cli match 20 3 3 movetime 300 threadsA 4 threadsB 1

# With 8 seeded random opening plies (seed 42) so games diverge
./target/release/taikyokushogi-cli match 20 3 3 open 8 seed 42

# NNUE (side A) vs the hand-crafted evaluator (side B), 200 ms/move
./target/release/taikyokushogi-cli match 100 3 3 netA nets/experimental-v1.tkn.zst \
    movetime 200 open 8 seed 42
```

Because `threads` only changes how the same search is explored, Elo from
this comparison is the Lazy-SMP gain for the given depth/time budget on your
machine — run ≥ 100 games (or `sprt`) before quoting a number. With the
default `open 0` every game replays the *same* deterministic opening, which
is fine for regression checks but underestimates real strength variance;
prefer `open 6..=10` for measurement.

The same machinery is available as a library:

```rust
use taikyokushogi::elo::{self, EngineConfig, MatchConfig, Sprt};

let cfg = MatchConfig {
    games: 50,
    a: EngineConfig::depth(2),
    b: EngineConfig::depth(3),
    ..Default::default()
};
let report = elo::run_match(&cfg);   // report.elo, report.margin95
let sprt = elo::run_sprt(&cfg, &Sprt::default());

// Give side A four Lazy-SMP workers while side B stays single-threaded
// (EngineConfig.threads defaults to search::DEFAULT_THREADS = 1)
let smp_cfg = MatchConfig {
    a: EngineConfig { threads: 4, ..EngineConfig::depth(3) },
    ..cfg
};
```

Elo math follows the standard logistic model (`expected_score`,
`elo_from_score`, `Wdl::elo` / `elo_interval95`), with SPRT bounds
`±ln((1-β)/α)` in the Gaussian approximation used by fishtest.

The latest recorded absolute-strength estimate — a self-referential Elo depth
ladder anchored at depth 1 = 0 — is in [STRENGTH.md](STRENGTH.md). It is dated;
run `make strength` or `cargo run --release --example elo_report` to measure
the current checkout.

## Other command-line tools

```bash
# Start the full debug/analysis REPL
cargo run --release --bin debug-cli

# Deep analysis commands, or any of the regular CLI commands
cargo run --release --bin debug-cli -- --position startpos "debug analyze 3"
cargo run --release --bin debug-cli -- --position startpos "debug move e34A12 4"

# Legacy shorthand: search the initial position at depth 5 with a 10 s limit
cargo run --release --bin debug-cli 5 10000

# Generate 100 self-play games (depth 3, 500-move cap, 4 workers, 200 ms per move)
cargo run --release --bin selfplay 100 3 500 4 200
# -> writes training_data/samples_*.bin and training_data/games.db
```

`debug-cli` provides the full `taikyokushogi-cli` command set plus the deeper
`debug analyze`, `debug position` and `debug move` reports. The old positional
form `<depth> <time_ms> [--debug|-d]` remains available for quick searches.
`selfplay` takes `<num_games> <depth> <max_moves> <num_workers> <time_limit_ms>`
(defaults: 10 / 2 / 500 / 4 / 500; `max_moves=0` is unlimited).

The NNUE tool is `cargo run --release --bin nnue --
<classes|gen-classes|info|verify|random-net|export|gpu|gpu-train|dump-positions|explain|bench|multipv|tree|stability|critical|pieces|ablate> ...
(the full set is the one printed by the binary with no args or an unknown
subcommand)
(`export <in.tkn[.zst]> <out.tkn>` re-saves a network as raw TKN1, also handy
for unpacking a shipped `.tkn.zst`) — see [NNUE.md](NNUE.md). GPU training is
`nnue gpu-train <data-dir> <out.tkn> [epochs] [batch] [samples|0=all] [init.tkn] [--lr L] [--debug]`
— see [NNUE.md](NNUE.md#training-on-any-gpu-with-burnwgpu).
