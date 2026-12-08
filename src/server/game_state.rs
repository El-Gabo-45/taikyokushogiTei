use std::sync::Arc;


use crate::{Board, Color, GameResult, Network};
use crate::server::types::{BoardResponse, CellData, MoveData, SseEvent};
use super::AppState;

/// State captured before an undo so `forward` can restore it exactly.
#[derive(Clone)]
pub struct UndoSnapshot {
    pub board: Board,
    pub move_log: String,
    pub score: i32,
    pub half_move: u32,
    pub game_over: bool,
}

pub struct GameState {
    /// Undone states, oldest first; a new move clears them.
    pub future: Vec<UndoSnapshot>,
    /// Incremented on every state change (new, reset, load, move, undo).
    /// Lets the server detect stale positions when an AI search finishes
    /// after another request modified the board.
    pub version: u64,
    pub board: Board,
    pub move_log: Vec<String>,
    pub score_history: Vec<i32>,
    pub half_move: u32,
    pub game_over: bool,
    /// Network attached to every board created by this game (if any).
    network: Option<Arc<Network>>,
}

impl GameState {
    #[must_use]
    pub fn new() -> Self {
        Self::new_with_network(None)
    }

    #[must_use]
    pub fn new_with_network(net: Option<Arc<Network>>) -> Self {
        let mut board = Board::initial();
        board.set_network(net.clone());
        let score = board.material_score();
        GameState {
            version: 0,
            future: Vec::new(),
            board,
            move_log: Vec::new(),
            score_history: vec![score],
            half_move: 0,
            game_over: false,
            network: net,
        }
    }

    pub fn reset(&mut self) {
        let version = self.version.wrapping_add(1);
        let network = self.network.clone();
        *self = GameState::new_with_network(network);
        self.version = version;
    }

    /// Replace the board from a TSFEN/load operation. The move log restarts
    /// at the imported position (the TSFEN format has no move history).
    pub fn set_board(&mut self, mut board: Board) {
        board.set_network(self.network.clone());
        self.board = board;
        self.move_log.clear();
        self.score_history = vec![self.board.material_score()];
        self.half_move = (self.board.move_number() - 1) * 2
            + u32::from(self.board.side_to_move() == Color::White);
        self.game_over = self.board.game_result().is_some();
        self.version = self.version.wrapping_add(1);
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// Helpers shared by handlers
// ============================================================

/// Serialize the board for the client.
#[must_use]
pub fn board_to_response(state: &GameState) -> BoardResponse {
    let mut board_data = Vec::with_capacity(crate::BOARD_SIZE);
    for r in 0..crate::BOARD_SIZE {
        let mut row = Vec::with_capacity(crate::BOARD_SIZE);
        for c in 0..crate::BOARD_SIZE {
            match state.board.get(r, c) {
                Some(piece) => row.push(Some(CellData {
                    piece: piece.abbrev().to_string(),
                    color: u8::from(piece.color == Color::White),
                    name: piece.name().to_string(),
                    value: piece.value(),
                    is_royal: piece.is_royal(),
                })),
                None => row.push(None),
            }
        }
        board_data.push(row);
    }

    let result = state.board.game_result().map(|r| match r {
        GameResult::BlackWins => "black_wins".into(),
        GameResult::WhiteWins => "white_wins".into(),
        GameResult::Draw => "draw".into(),
    });

    BoardResponse {
        board: board_data,
        side_to_move: u8::from(state.board.side_to_move() == Color::White),
        move_number: state.board.move_number(),
        black_pieces: state.board.piece_count(Color::Black),
        white_pieces: state.board.piece_count(Color::White),
        game_result: result,
        version: state.version,
        tsfen: state.board.to_tsfen(),
        eval_score: state.board.evaluate(),
        material_score: state.board.material_score(),
        no_progress_plies: state.board.no_progress_plies(),
        repetition_count: state.board.repetition_count(),
        repetition_limit: crate::types::REPETITION_LIMIT,
        repetition_reached: state.board.repetition_reached(),
        mode: "human_vs_ai",
        move_log: state.move_log.clone(),
        score_history: state.score_history.clone(),
        game_over: state.game_over,
    }
}

/// Legal destinations for the piece on `(r, c)`. Empty when the square is
/// empty or holds a piece of the side *not* to move.
#[must_use]
pub fn get_moves_for_square(state: &GameState, r: usize, c: usize) -> Vec<MoveData> {
    let cell = state.board.get(r, c);
    match cell {
        Some(piece) if piece.color == state.board.side_to_move() => {}
        _ => return vec![],
    }

    let all_moves = state.board.legal_moves();
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for m in &all_moves {
        let from = m.from();
        if from.row == r && from.col == c {
            let to = m.to();
            let key = (to.row, to.col, m.is_promotion(), m.is_igui(), m.mid_sq());
            if seen.insert(key) {
                result.push(MoveData {
                    from: None,
                    to: [to.row, to.col],
                    promotion: m.is_promotion(),
                    is_igui: m.is_igui(),
                    captured: m.captured().map(std::string::ToString::to_string),
                    mid_sq: m.mid_sq(),
                });
            }
        }
    }
    result
}

/// Parameters for applying a coordinate move to [`GameState`].
#[derive(Clone, Copy)]
pub struct ApplyMoveArgs {
    pub fr: usize,
    pub fc: usize,
    pub tr: usize,
    pub tc: usize,
    pub promotion: bool,
    pub mid_sq: Option<usize>,
}

/// Apply a coordinate move if a matching legal move exists. Returns `false`
/// for coordinates that are out of bounds, empty, or not legal.
pub fn apply_move_to_board(state: &mut GameState, args: ApplyMoveArgs) -> bool {
    let ApplyMoveArgs {
        fr,
        fc,
        tr,
        tc,
        promotion,
        mid_sq,
    } = args;
    if fr >= crate::BOARD_SIZE
        || fc >= crate::BOARD_SIZE
        || tr >= crate::BOARD_SIZE
        || tc >= crate::BOARD_SIZE
    {
        return false;
    }

    let piece = match state.board.get(fr, fc) {
        Some(p) => p.abbrev().to_string(),
        None => return false,
    };
    let side = state.board.side_to_move().to_string();

    let from_sq = crate::BOARD_SIZE * fr + fc;
    let to_sq = crate::BOARD_SIZE * tr + tc;

    let legal_moves = state.board.legal_moves();
    for m in &legal_moves {
        let raw = m.raw();
        // For igui moves, `mid_sq` identifies which adjacent victim is
        // captured when from == to. Without it, several igui moves collide on
        // the same coordinates and the wrong one may be applied.
        let mid_match = mid_sq.is_none_or(|ms| raw.mid_sq as usize == ms);
        if raw.from_sq as usize == from_sq
            && raw.to_sq as usize == to_sq
            && m.is_promotion() == promotion
            && mid_match
        {
            state.board.apply(m);
            state.future.clear();
            record_move(
                state,
                crate::server::MoveRecord {
                    side: &side,
                    piece: &piece,
                    fr,
                    fc,
                    tr,
                    tc,
                    promotion,
                },
            );
            if state.board.game_result().is_some() {
                state.game_over = true;
            }
            return true;
        }
    }
    false
}

/// Metadata for recording an applied move in [`GameState`].
#[derive(Clone, Copy)]
pub struct MoveRecord<'a> {
    pub side: &'a str,
    pub piece: &'a str,
    pub fr: usize,
    pub fc: usize,
    pub tr: usize,
    pub tc: usize,
    pub promotion: bool,
}

/// Append a move to the log, refresh the material score history and bump the
/// state version. Must be called exactly once per applied move.
pub fn record_move(state: &mut GameState, rec: MoveRecord<'_>) {
    let MoveRecord {
        side,
        piece,
        fr,
        fc,
        tr,
        tc,
        promotion,
    } = rec;
    state.half_move += 1;
    let promo = if promotion { "+" } else { "" };
    state.move_log.push(format!(
        "{}. {}: {} ({},{})-({},{}){}",
        state.half_move, side, piece, fr, fc, tr, tc, promo
    ));
    state.score_history.push(state.board.material_score());
    state.version = state.version.wrapping_add(1);
}

/// Broadcast an SSE event to all `/api/sse/state` subscribers. Best-effort:
/// slow subscribers are dropped (channel is bounded at 256).
pub fn broadcast_sse(app: &Arc<AppState>, event: &crate::server::types::SseEvent) {
    let _ = app.sse_broadcaster.send(event.clone());
}

/// Build an `SseEvent` from the current game state.
pub fn sse_event(_app: &Arc<AppState>, state: &GameState, kind: &str, message: &str) -> SseEvent {
    let board = &state.board;
    SseEvent {
        event: kind.to_string(),
        version: state.version,
        tsfen: board.to_tsfen(),
        side_to_move: u8::from(board.side_to_move() == Color::White),
        repetition_count: board.repetition_count(),
        repetition_reached: board.repetition_reached(),
        game_over: state.game_over,
        message: message.to_string(),
    }
}

// ============================================================
// Router
// ============================================================
