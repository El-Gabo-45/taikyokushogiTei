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
//! excluded: this module exposes the full position/search state needed by the
//! same web frontend that talks to the HTTP API.

#![allow(
    clippy::doc_markdown,
    clippy::missing_errors_doc,
    clippy::must_use_candidate,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
// wasm-bindgen exports must keep their JavaScript-visible signatures: the flat
// coordinate arguments, the raw `Vec<Vec<Option<_>>>` JSON mirror type and the
// owned-string getters are part of the browser API. The pedantic lints above
// would only add noise or force annotations the JS side cannot see.

use crate::{Board, Color};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Serialize, Deserialize)]
struct CellJson {
    piece: String,
    color: u8,
    name: String,
    value: i32,
    is_royal: bool,
}

#[derive(Serialize, Deserialize)]
struct BoardJson {
    board: Vec<Vec<Option<CellJson>>>,
    side_to_move: u8,
    move_number: u32,
    black_pieces: usize,
    white_pieces: usize,
    game_result: Option<String>,
    version: u64,
    tsfen: String,
    eval_score: i32,
    material_score: i32,
    no_progress_plies: u32,
    /// Absolute half-move counter (plies played), like the server's status.
    half_move: u32,
    mode: String,
    move_log: Vec<String>,
    score_history: Vec<i32>,
    game_over: bool,
    /// How many times the current position has occurred (repetition draw at 3).
    repetition_count: u32,
    /// The repetition limit (3 by default).
    repetition_limit: u32,
    /// True when the three-fold repetition has been reached (draw).
    repetition_reached: bool,
}

#[derive(Serialize, Deserialize)]
struct MoveJson {
    from: Option<[usize; 2]>,
    to: [usize; 2],
    promotion: bool,
    is_igui: bool,
    captured: Option<String>,
    mid_sq: Option<usize>,
}

#[derive(Serialize, Deserialize)]
struct RootMoveJson {
    mv: MoveJson,
    score: i32,
}

#[derive(Serialize, Deserialize)]
struct SearchJson {
    ok: bool,
    best_move: Option<MoveJson>,
    score: i32,
    nodes: u64,
    time_ms: u64,
    depth: u32,
    hashfull: u16,
    pv: Vec<MoveJson>,
    root_moves: Vec<RootMoveJson>,
    tsfen: String,
}

#[derive(Serialize, Deserialize)]
struct MoveResultJson {
    ok: bool,
    error: Option<String>,
    board: BoardJson,
    last_move: Option<MoveJson>,
}

#[derive(Serialize, Deserialize)]
struct NavigateJson {
    ok: bool,
    error: Option<String>,
    board: BoardJson,
    ply: usize,
    timeline_len: usize,
}

#[derive(Clone)]
struct Snapshot {
    board: Board,
    move_log: Vec<String>,
    score_history: Vec<i32>,
    half_move: u32,
    version: u64,
}

/// A Taikyoku Shogi engine instance running entirely in the browser.
#[wasm_bindgen]
pub struct WasmEngine {
    board: Board,
    version: u64,
    move_log: Vec<String>,
    score_history: Vec<i32>,
    /// Absolute half-move counter; the server uses it to number the move log
    /// and reports it through `/api/status` and `/api/history`.
    half_move: u32,
    /// States after each undone ply, for redo. Undo itself uses
    /// `Board::undo_move()`, which restores the repetition counters and the
    /// no-progress counter exactly like the native server does; rebuilding
    /// from TSFEN would silently reset both.
    future: Vec<Snapshot>,
}

/// Same snake_case strings the HTTP API uses, so exports and the game-over
/// banner read identically in both backends.
fn result_str(result: crate::GameResult) -> &'static str {
    match result {
        crate::GameResult::BlackWins => "black_wins",
        crate::GameResult::WhiteWins => "white_wins",
        crate::GameResult::Draw => "draw",
    }
}

fn move_json(m: &crate::Move) -> MoveJson {
    let from = m.from();
    let to = m.to();
    let raw = m.raw();
    MoveJson {
        from: Some([from.row, from.col]),
        to: [to.row, to.col],
        promotion: m.is_promotion(),
        is_igui: m.is_igui(),
        captured: (raw.captured_piece != 0)
            .then(|| crate::pieces::abbrev(raw.captured_piece).to_owned()),
        mid_sq: (raw.mid_sq != crate::types::INVALID_SQ).then_some(raw.mid_sq as usize),
    }
}

#[wasm_bindgen]
impl WasmEngine {
    /// Create an engine at the standard initial position.
    #[wasm_bindgen(constructor)]
    pub fn new() -> WasmEngine {
        console_error_panic_hook::set_once();
        let score = Board::initial().material_score();
        WasmEngine {
            board: Board::initial(),
            version: 0,
            move_log: Vec::new(),
            score_history: vec![score],
            half_move: 0,
            future: Vec::new(),
        }
    }

    fn board_json(&self) -> BoardJson {
        let mut board = Vec::with_capacity(36);
        for r in 0..36 {
            let mut row = Vec::with_capacity(36);
            for c in 0..36 {
                row.push(self.board.get(r, c).map(|p| CellJson {
                    piece: p.abbrev().to_owned(),
                    color: p.color as u8,
                    name: p.name().to_owned(),
                    value: p.value(),
                    is_royal: p.is_royal(),
                }));
            }
            board.push(row);
        }
        BoardJson {
            board,
            side_to_move: self.board.side_to_move() as u8,
            move_number: self.board.move_number(),
            black_pieces: self.board.piece_count(Color::Black),
            white_pieces: self.board.piece_count(Color::White),
            game_result: self.board.game_result().map(|r| result_str(r).to_owned()),
            version: self.version,
            tsfen: self.board.to_tsfen(),
            eval_score: self.board.evaluate(),
            material_score: self.board.material_score(),
            no_progress_plies: self.board.no_progress_plies(),
            half_move: self.half_move,
            mode: "human_vs_ai".to_owned(),
            move_log: self.move_log.clone(),
            score_history: self.score_history.clone(),
            game_over: self.board.game_result().is_some(),
            repetition_count: self.board.repetition_count(),
            repetition_limit: crate::types::REPETITION_LIMIT,
            repetition_reached: self.board.repetition_reached(),
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            board: self.board.clone(),
            move_log: self.move_log.clone(),
            score_history: self.score_history.clone(),
            half_move: self.half_move,
            version: self.version,
        }
    }

    /// Full board state as JSON, matching the HTTP `/api/state` shape.
    pub fn state_json(&self) -> String {
        serde_json::to_string(&self.board_json()).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Export the current position as TSFEN.
    pub fn tsfen(&self) -> String {
        self.board.to_tsfen()
    }

    /// Load a TSFEN position. Returns an error message for invalid input.
    pub fn set_position(&mut self, tsfen: &str) -> Result<(), JsValue> {
        let board = Board::from_tsfen(tsfen).map_err(|e| JsValue::from_str(&e))?;
        self.board = board;
        self.version += 1;
        self.move_log.clear();
        self.score_history = vec![self.board.material_score()];
        self.half_move = (self.board.move_number() - 1) * 2
            + u32::from(self.board.side_to_move() == Color::White);
        self.future.clear();
        Ok(())
    }

    /// Reset to the initial position.
    pub fn reset(&mut self) {
        self.board = Board::initial();
        self.version += 1;
        self.move_log.clear();
        self.score_history = vec![self.board.material_score()];
        self.half_move = 0;
        self.future.clear();
    }

    /// All legal moves as JSON, matching `/api/legal-moves`.
    pub fn legal_moves_json(&self) -> String {
        let moves: Vec<MoveJson> = self.board.legal_moves().iter().map(move_json).collect();
        let side = self.board.side_to_move() as u8;
        let game_over = self.board.game_result().is_some();
        format!(
            "{{\"moves\":{},\"count\":{},\"side_to_move\":{side},\"game_over\":{game_over}}}",
            serde_json::to_string(&moves).unwrap_or_else(|_| "[]".to_owned()),
            moves.len()
        )
    }

    /// Apply a move by board coordinates; returns the new state as JSON.
    pub fn apply_coord(
        &mut self,
        fr: usize,
        fc: usize,
        tr: usize,
        tc: usize,
        promotion: bool,
        mid_sq: Option<usize>,
    ) -> Result<String, JsValue> {
        let side_before = self.board.side_to_move() as u8;
        let piece = self
            .board
            .get(fr, fc)
            .map(|p| p.abbrev().to_owned())
            .unwrap_or_default();
        match self
            .board
            .apply_by_coord((fr, fc), (tr, tc), promotion, mid_sq)
        {
            Ok(()) => {
                self.half_move += 1;
                // Identical to the server's `record_move` line format, including
                // its half-move numbering (also for imported positions).
                self.move_log.push(format!(
                    "{}. {}: {} ({fr},{fc})-({tr},{tc}){}",
                    self.half_move,
                    if side_before == 0 { "Black" } else { "White" },
                    piece,
                    if promotion { "+" } else { "" }
                ));
                self.score_history.push(self.board.material_score());
                self.version += 1;
                self.future.clear();
                let result = MoveResultJson {
                    ok: true,
                    error: None,
                    board: self.board_json(),
                    last_move: None,
                };
                Ok(serde_json::to_string(&result).unwrap_or_else(|_| "{}".to_owned()))
            }
            Err(e) => Err(JsValue::from_str(&format!("{e:?}"))),
        }
    }

    /// Undo one or more plies, returning a JSON navigation response.
    pub fn undo_json(&mut self, plies: u32) -> String {
        let mut undone = 0usize;
        for _ in 0..plies {
            // Save the state for redo, then undo on the board itself: this
            // restores repetition counts, no-progress plies and the move log
            // exactly as the native server's undo does.
            self.future.push(self.snapshot());
            if !self.board.undo() {
                self.future.pop();
                break;
            }
            self.move_log.pop();
            if self.score_history.len() > 1 {
                self.score_history.pop();
            }
            self.half_move = self.half_move.saturating_sub(1);
            self.version += 1;
            undone += 1;
        }
        self.navigate_json(
            undone > 0,
            if undone > 0 {
                None
            } else {
                Some("Nothing to undo".into())
            },
        )
    }

    /// Redo previously undone plies, returning a JSON navigation response.
    pub fn forward_json(&mut self, plies: u32) -> String {
        let mut moved = 0usize;
        for _ in 0..plies {
            let Some(next) = self.future.pop() else { break };
            self.board = next.board;
            self.move_log = next.move_log;
            self.score_history = next.score_history;
            self.half_move = next.half_move;
            self.version = next.version + 1;
            moved += 1;
        }
        self.navigate_json(
            moved > 0,
            if moved > 0 {
                None
            } else {
                Some("Nothing to redo".into())
            },
        )
    }

    /// Jump to an absolute ply from the start of the game.
    pub fn goto_json(&mut self, ply: u32) -> String {
        let target = (ply as usize).min(self.move_log.len());
        while self.move_log.len() > target {
            let response: NavigateJson =
                serde_json::from_str(&self.undo_json(1)).unwrap_or(NavigateJson {
                    ok: false,
                    error: None,
                    board: self.board_json(),
                    ply: self.move_log.len(),
                    timeline_len: self.timeline_len(),
                });
            if !response.ok {
                break;
            }
        }
        while self.move_log.len() < target {
            let response: NavigateJson =
                serde_json::from_str(&self.forward_json(1)).unwrap_or(NavigateJson {
                    ok: false,
                    error: None,
                    board: self.board_json(),
                    ply: self.move_log.len(),
                    timeline_len: self.timeline_len(),
                });
            if !response.ok {
                break;
            }
        }
        let ok = self.move_log.len() == target;
        self.navigate_json(
            ok,
            if ok {
                None
            } else {
                Some("Could not reach ply".into())
            },
        )
    }

    fn timeline_len(&self) -> usize {
        self.move_log.len() + self.future.len()
    }

    fn navigate_json(&self, ok: bool, error: Option<String>) -> String {
        let response = NavigateJson {
            ok,
            error,
            board: self.board_json(),
            ply: self.move_log.len(),
            timeline_len: self.timeline_len(),
        };
        serde_json::to_string(&response).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Repetition info for the current position (mirrors `GET /api/repetition`).
    pub fn repetition_json(&self) -> String {
        serde_json::json!({
            "repetition_count": self.board.repetition_count(),
            "repetition_limit": crate::types::REPETITION_LIMIT,
            "repetition_reached": self.board.repetition_reached(),
            "tsfen": self.board.to_tsfen(),
            "side_to_move": self.board.side_to_move() as u8,
        })
        .to_string()
    }

    /// Static evaluation from the side-to-move's perspective, in centipawns.
    pub fn evaluate(&self) -> i32 {
        self.board.evaluate()
    }

    /// Attach a raw TKN1 network image supplied from JavaScript (`Uint8Array`).
    pub fn load_network(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        let net =
            crate::Network::from_bytes(bytes).map_err(|e| JsValue::from_str(&e.to_string()))?;
        self.board.set_network(Some(std::sync::Arc::new(net)));
        // The HTTP backend does not append a history point when a network is
        // attached; keep the material chart identical in both modes.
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

    /// Search the current position; returns an `/api/search`-shaped JSON string.
    /// The board is not modified.
    pub fn search(&mut self, depth: u32, time_ms: u32) -> String {
        // Same clamp and same reported depth as /api/search, so telemetry is
        // identical whether the UI runs against the server or this module.
        let depth = depth.min(12);
        let mut pv = Vec::new();
        let (best, score, nodes, elapsed_ms, root_moves) = if depth == 0 {
            // The server treats depth 0 as the random controller and returns
            // empty root candidates; mirror it here instead of running a
            // zero-depth alphabeta search.
            // std::time::Instant is unavailable on wasm32-unknown-unknown;
            // the random controller is instantaneous, so report 0 ms.
            (self.board.random_move(), 0, 0, 0, Vec::new())
        } else {
            let result = self
                .board
                .search_with_callback(depth, u64::from(time_ms), |info| {
                    if let Some(m) = info.best_move {
                        pv.push(move_json(&m));
                    }
                });
            let roots = crate::root_candidates(5)
                .into_iter()
                .map(|(m, score)| RootMoveJson {
                    mv: move_json(&m),
                    score,
                })
                .collect();
            (
                result.best_move,
                result.score,
                result.nodes,
                result.time_ms,
                roots,
            )
        };
        let response = SearchJson {
            ok: best.is_some(),
            best_move: best.as_ref().map(move_json),
            score,
            nodes,
            time_ms: elapsed_ms,
            depth,
            hashfull: crate::hashfull(),
            pv,
            root_moves,
            tsfen: self.board.to_tsfen(),
        };
        serde_json::to_string(&response).unwrap_or_else(|_| "{}".to_owned())
    }
}

#[wasm_bindgen]
impl WasmEngine {
    /// Engine metadata that the HTTP `/api/engine-info` endpoint also exposes.
    #[wasm_bindgen(js_name = engineVersion)]
    pub fn engine_version(&self) -> String {
        crate::VERSION.to_owned()
    }

    #[wasm_bindgen(js_name = hashMb)]
    pub fn hash_mb(&self) -> usize {
        crate::hash_mb()
    }
}

impl Default for WasmEngine {
    fn default() -> Self {
        Self::new()
    }
}
