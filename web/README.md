# Frontend (web/) — development

Requirements: Node.js 20.19+ or 22.12+ (Vite 8 requirement) and `npm`.

Install and development:

```bash
cd web
npm install
npm run dev   # development mode (vite)

# production build
npm run build
```

The Rust server serves the `web/dist` content when built; during development use Vite's dev server and configure a proxy for calls to the Rust backend if needed.

Tests (vitest, no browser needed):

```bash
npm test          # run once
npm run test:watch
```

The suite covers the API client (URLs, payloads, error mapping), the game
state machine (init/play/undo/AI/analysis/auto-play guard), the pure view
helpers (flip, zoom clamp, score formatting/chart), the kanji table, the
piece lexicon (filtering, lookup and labels) and the game-file exporters
(JSON shape/CLI compatibility and PGN tags/move text).

## Tooling (lint / type check / tests / format)

- Type check: `npx tsc --noEmit` (also run by `npm run build` as part of
  `tsc && vite build`).
- Lint: `npm run lint` (ESLint 9 flat config, `eslint.config.js`, over `src`).
- Tests: `npm test` (Vitest, `vitest.config.ts`).
- From the repository root these are wrapped by the Makefile:
  `make web-lint`, `make web-typecheck`, `make web-test`, `make web-check`
  (lint + typecheck + test).
- **Formatting**: no dedicated TypeScript formatter is installed/configured
  (no prettier). Formatting is verified via the TypeScript/ESLint toolchain
  above.

## Game export

The **Export JSON** button below the move log downloads the current game
record. The top-level `tsfen`, `moves`, `side` (`"b"`/`"w"`) and
`move_number` fields match the CLI's `GameFile`, so the file can be loaded
with:

```text
taikyokushogi-cli
> load taikyoku-game-20261110-153012-move-42.json
```

The exporter also adds informational fields (`format`, `version`,
`exported_at`, `app`, `engine`, `result`, piece counts, no-progress plies).
The CLI ignores unknown JSON fields, so they do not affect loading.

**Export PGN** writes a PGN-style record with conventional tags (`Event`,
`Date`, `Variant`, `Result`, `Engine`, …) and one token per move, e.g.
`1. BG.F34-B30 BG.e3-F30 *`. It is intended for reading and sharing:
Taikyoku's 36×36 board and 301 piece types are not covered by the PGN
standard, so no chess GUI can replay it as a normal game. Use JSON to resume
a game in the CLI.

Both buttons use the timestamped name
`taikyoku-game-YYYYMMDD-HHMMSS-move-N.{json,pgn}`.

## Piece index

The sidebar hosts a browsable piece lexicon backed by the generated piece
database (`web/src/data/pieces.json` in the frontend source, the same source
behind the WASM engine and the REST `/api/pieces` endpoint). The list is
searchable by English name, kanji glyph or abbreviation and renders all 301
piece types (all of them with kanji glyphs); selecting one shows its detail
(abbreviation, value, clickable promotion and promoted-from links, movement
metadata and a movement diagram generated from the engine's slide/jump
descriptors) with a **← Back** control to return to the list.

This is a port of the piece index from the GitHub Pages play page
(https://taikyoku-shogi.github.io/play). Thanks to the
[taikyoku-shogi.github.io](https://github.com/taikyoku-shogi/taikyoku-shogi.github.io)
project (MIT) for the reference and the promoted-piece kanji data.

## Themes and appearance

The sidebar's **Appearance** panel picks one of eight built-in themes, changes
the board style (classic / plain / contrast) and the piece style (wooden / flat /
outline), and edits ten opaque colours. Editing any of those clones the active
theme into a custom one saved in `localStorage`. Use **Download JSON** / **Copy
JSON** to share it, or paste JSON (or choose a file) in **Load / share a theme**
to import one. The exact format is documented in
[`docs/THEMES.md`](../docs/THEMES.md) and linked from the Help modal.

The board renderer consumes a resolved `Theme` object from
`src/game/themes.ts`; the page scheme is mapped to `data-theme` in
`src/styles/vars.css`, so imported themes need no CSS.

## Input and mobile

Pieces can be dragged with mouse, pen or touch onto a legal destination; a
tap without movement still selects, so click-click and keyboard board
navigation are unchanged. Toggle it with the **Drag** button. The **Fit**
button (and the automatic fit at startup on narrow screens) scales the 36×36
board to the viewport; disabling drag restores native touch panning on a zoomed
board.

The page ships canonical URL, `robots.txt`, `sitemap.xml`, Open Graph/Twitter
cards and `SoftwareApplication` JSON-LD so search engines and social previews
describe the project correctly.

Search depths accept up to 12 everywhere (quick mode, per-side players,
analysis and one-shot Analyze). Both backends clamp to the same limit and
report the clamped value; the WASM backend uses the same generated piece
database, move-log format and score-history perspective as the HTTP server.
`make pages` rebuilds `wasm-pkg`, the frontend and `dist/wasm` together.

Note: the compiled `web/dist/` is committed to the repository (see `web/.gitignore`) so the Rust server can serve it without a Node.js toolchain. If the directory is missing or stale, run `npm run build`; the CI workflow rebuilds it automatically.
