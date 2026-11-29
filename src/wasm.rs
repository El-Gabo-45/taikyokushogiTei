//! Browser bindings for the engine core.
//!
//! Build with:
//!
//! ```sh
//! wasm-pack build --target web --out-dir web/wasm-pkg \
//!   --no-default-features --features wasm --release
//! ```
//!
//! The native server, SQLite research tools and zstd network loader are all
//! excluded: this module exposes only the pure position/search core, so the
//! resulting `.wasm` is small enough to load on GitHub Pages.

use crate::Board;
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct SearchJson {
    best_move: Option<String>,
    score: i32,
    nodes: u64,
    time_ms: u64,
    depth: u32,
}

/// A Taikyoku Shogi engine instance running entirely in the browser.
#[wasm_bindgen]
pub struct WasmEngine {
    board: Board,
}

#[wasm_bindgen]
impl WasmEngine {
    /// Create an engine at the standard initial position.
    #[wasm_bindgen(constructor)]
    pub fn new() -> WasmEngine {
        console_error_panic_hook::set_once();
        WasmEngine {
            board: Board::initial(),
        }
    }

    /// Export the current position as TSFEN.
    pub fn tsfen(&self) -> String {
        self.board.to_tsfen()
    }

    /// Load a TSFEN position. Returns an error message for invalid input.
    pub fn set_position(&mut self, tsfen: &str) -> Result<(), JsValue> {
        let board = Board::from_tsfen(tsfen).map_err(|e| JsValue::from_str(&e))?;
        self.board = board;
        Ok(())
    }

    /// Reset to the initial position.
    pub fn reset(&mut self) {
        self.board = Board::initial();
    }

    /// Number of legal moves in the current position.
    pub fn legal_move_count(&self) -> usize {
        self.board.legal_moves().len()
    }

    /// Static evaluation from the side-to-move's perspective, in centipawns.
    pub fn evaluate(&self) -> i32 {
        self.board.evaluate()
    }

    /// Attach a raw TKN1 network image supplied from JavaScript (`Uint8Array`).
    ///
    /// Compressed `.tkn.zst` files are native-only; decompress them in JS or
    /// serve a raw `.tkn` to the browser.
    pub fn load_network(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let net =
            crate::Network::from_bytes(bytes).map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.board.set_network(Some(std::sync::Arc::new(net)));
        Ok(())
    }

    /// Detach the network and return to the hand-crafted evaluator.
    pub fn clear_network(&mut self) {
        self.board.set_network(None);
    }

    /// Whether a network is currently attached.
    pub fn has_network(&self) -> bool {
        self.board.network().is_some()
    }

    /// Count legal move sequences to `depth` (regression/verification helper).
    pub fn perft(&mut self, depth: u32) -> u64 {
        self.board.perft(depth.min(4))
    }

    /// Search the current position and return a JSON summary.
    ///
    /// JSON fields: `best_move` (string or null), `score`, `nodes`, `time_ms`,
    /// `depth`. The board is not modified.
    pub fn search(&mut self, depth: u32, time_ms: u32) -> String {
        let result = self.board.search(depth.min(8), u64::from(time_ms));
        let best_move = result.best_move.map(|m| {
            let from = m.from();
            let to = m.to();
            format!("{}{}{}{}", from.row, from.col, to.row, to.col)
        });
        serde_json::to_string(&SearchJson {
            best_move,
            score: result.score,
            nodes: result.nodes,
            time_ms: result.time_ms,
            depth,
        })
        .unwrap_or_else(|_| "{}".to_owned())
    }
}

impl Default for WasmEngine {
    fn default() -> Self {
        Self::new()
    }
}
