# WebAssembly build (for GitHub Pages)

The engine core can be compiled to `wasm32-unknown-unknown` and run entirely in
the browser. The native-only pieces are excluded from this build:

- `server` (axum/tokio HTTP server)
- `research-db` (SQLite-backed research tools)
- `net-zstd` (zstd-compressed network files)

## One-time setup

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
```

## Build

```sh
make wasm
# or: bash scripts/build-wasm.sh
```

Output goes to `web/wasm-pkg/`:

- `taikyokushogi.js` — ESM glue (`init()` + `WasmEngine`)
- `taikyokushogi_bg.wasm` — ~217 KiB engine core
- `taikyokushogi.d.ts` — TypeScript types

`wasm-opt` is disabled in `Cargo.toml` because the bundled binary rejects the
bulk-memory instructions emitted by current Rust std; browsers support them
natively.

## Use from JavaScript

```js
import init, { WasmEngine } from './wasm/taikyokushogi.js';

await init();
const engine = new WasmEngine();
engine.reset();
engine.set_position(engine.tsfen());
const legal = engine.legal_move_count();
const result = JSON.parse(engine.search(3, 2000));
console.log(result.best_move, result.score, result.nodes);
console.log('perft(2) =', engine.perft(2)); // 261150
```

`search()` returns a JSON string with `best_move`, `score`, `nodes`, `time_ms`
and `depth`. It does **not** modify the position; call `set_position()` to load
a TSFEN before searching. `perft()` returns a JS `BigInt` (wrap it in
`Number(...)` for display). The time budget is a `u32` (milliseconds), so pass a
plain number, not `500n`.

## Same UI, with or without a server

The normal `index.html` uses a swappable API backend:

- `?engine=server` — always use the HTTP API.
- `?engine=wasm` — always use the in-browser engine.
- default (auto) — use the server when `/api/health` responds, otherwise WASM.

A `WASM` badge appears in the header and the Engine tools panel gains a
`.tkn` file picker to attach a network. Everything else — moves, undo/forward,
review slider, analysis panel, arrows, game library — is the same code path.

The WASM backend implements the whole `/api/*` surface in TypeScript
(`web/src/api/wasm.ts`): board state, legal moves, apply/search/undo/forward/goto,
perft, piece info, engine info and diagnostics stubs. Search results include
`pv` and `root_moves` just like the HTTP API.

`web-time` replaces `std::time::Instant` in the search core on wasm32 (std's
clock panics there), and `console_error_panic_hook` forwards Rust panics to the
browser console.

### NNUE in the browser

The TKN1 network loader is part of the core and works in wasm. Pass the file
bytes from JavaScript — there is no filesystem:

```js
const bytes = new Uint8Array(await (await fetch('net.tkn')).arrayBuffer());
engine.load_network(bytes);   // throws with a readable message on bad files
console.log(engine.has_network());
engine.clear_network();       // back to the hand-crafted evaluator
```

Only **raw `.tkn`** images are supported in wasm: `.tkn.zst` needs the native
`net-zstd` feature (bundled C library). Decompress to raw TKN1 before shipping
the file to the browser. The demo page has a file picker to try it.

If the demo stays at "Loading engine…", you opened the HTML with `file://` or
did not run `make pages`: the WASM module must be fetched over HTTP from
`/wasm/taikyokushogi.js`.

## GitHub Pages

```sh
make pages
# output: web/dist/  (current frontend + web/dist/wasm/)
```

`scripts/build-pages.sh` builds the wasm package, runs `npm run build`, then
`scripts/build-pages.sh` builds the wasm package, runs `npm run build`, then
copies the wasm glue into `web/dist/wasm/` and the current interface screenshot
into `web/dist/screenshots/full-view.png`. The demo displays that screenshot.
A ready-to-use
`wasm-demo.html` is included in the static output: open `/wasm-demo.html`
locally or on Pages to see perft and a search running client-side.

The workflow `.github/workflows/wasm-pages.yml` does the same on every push to
`main` and on manual dispatch, then deploys `web/dist` with the official
`actions/deploy-pages` action. Enable Pages in the repository settings with
**Source = GitHub Actions**. Once the UI imports `./wasm/taikyokushogi.js`, the
engine will run client-side with no API server.
