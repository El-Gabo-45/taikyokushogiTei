# ATSI v0

Protocol adapter for `taikyoku-shogi.github.io/play`. It is a thin layer on
top of the same `Board` and `Searcher` used by USI: it does not change
movegen, search, or evaluation. Implementation: `src/atsi.rs`, binary
`taikyokushogi-atsi`.

## Usage

```sh
cargo run --release --bin taikyokushogi-atsi
# or, for the web:
websocketd --port=8080 ./target/release/taikyokushogi-atsi
```

`TAIKYOKU_ATSI_DEPTH` sets the search depth (default 3).

## Commands

| Command | Response |
|---|---|
| `atsiinit v0` | `atsiok` |
| `identify` | `info "name" "description" "author" "version"` |
| `time <seconds> [increment]` | — (budget: `increment + seconds/900`) |
| `player <0\|1>` | — |
| `startgame initial\|<tsfen>` | `move ...` if the engine plays first |
| `opmove <origin> <destination> [time] [opttime] [step]` | applies opponent move and responds `move ...` |
| `win` / `loss` / `draw` | `log Game over: ...` |
| `tsfen` | `log TSFEN: <tsfen>` |
| `setparam ...` | no effect (reserved) |
| `quit` | ends the session |

After each `move`, the engine emits `eval <cp>` (material from White's
perspective). The lion move is expressed with a third position.

## Square notation

Same as the original engine: file `36 - column` (1..36), rank `a`..`z` and
then doubled letters `aa`..`jj`. Example: `19aa`.

## Features added from tomatene-v1

- `src/eval/positional.rs`: centrality and royal-proximity bonuses, folded
  into the PSQT table (zero incremental cost). **Disabled by default**:
  `TAIKYOKU_POSITIONAL=1` enables them. This keeps existing eval and strength
  tests unchanged.
- `src/reverse_attack.rs`: inverse attack index (auxiliary, does not touch
  movegen).
- `src/piece_features.rs`: features derived from movement descriptors
  (`taikyokushogi-cli piece-features` exports JSON).
