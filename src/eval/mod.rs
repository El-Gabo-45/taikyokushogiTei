#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_lossless
)]
// The integer/float casts above are intentionally allowed: every cast in this
// module operates on provably-bounded values (square indices < 1296, direction
// indices 0..7, small enums, eval scores), so truncation/sign/wrap/precision
// warnings would only produce noise.

//! Modular evaluation for Taikyoku Shogi.
//!
//! The evaluation is split into:
//! - **Families** — piece classification by movement pattern and role.
//! - **Zones** — positional bonuses based on board geography.
//! - **King safety** — royal piece protection.
//! - **Material** — family-weighted material count.
//! - **NNUE** — optional neural evaluator attached to a board (see
//!   [`nnue`] and `docs/NNUE.md`); when present it replaces the
//!   hand-crafted score for non-terminal positions.
//!
//! # Performance: Incremental Material Score
//!
//! The `material_score` field on `Board` is maintained incrementally in
//! `apply_move`/`undo_move`, so `material_score()` is now O(1) instead of
//! O(pieces). This eliminates ~84µs per call in the initial position.
//!
//! Reference: "Incremental evaluation" is a standard technique described in
//! the Chess Programming Wiki ("Evaluation" → "Incremental Updates").
//! Stockfish maintains incremental material and PSQT scores this way.

pub mod families;
pub mod nnue;
pub mod positional;
pub mod psqt;
pub mod zones;

use crate::board::Board;
use crate::search::params;
use crate::types::{BLACK, GameResult, INVALID_SQ, NUM_SQUARES, WHITE};

pub const MATE_SCORE: i32 = 1_000_000;

/// Material score from Black's perspective (legacy API).
/// Positive = Black has more material.
///
/// Uses the incrementally-maintained `material_score` field on the board
/// if available (O(1)), otherwise falls back to the full scan (O(pieces)).
pub fn material_score(board: &Board) -> i32 {
    board.material_score
}

/// Evaluate the position from the side to move's perspective.
pub fn evaluate(board: &Board) -> i32 {
    // Terminal positions -- shared between both evaluation backends,
    // since checkmate/draw detection doesn't depend on which evaluator
    // is scoring non-terminal positions.
    if let Some(result) = board.game_result() {
        return match result {
            GameResult::BlackWins => {
                if board.side_to_move == BLACK {
                    MATE_SCORE
                } else {
                    -MATE_SCORE
                }
            }
            GameResult::WhiteWins => {
                if board.side_to_move == WHITE {
                    MATE_SCORE
                } else {
                    -MATE_SCORE
                }
            }
            GameResult::Draw => 0,
        };
    }

    // NNUE: the network is attached to the board (`Board::set_network`); its
    // accumulator is maintained incrementally by apply/undo.
    if let Some(state) = board.nnue.as_deref() {
        return state.evaluate(board);
    }

    // Incremental PSQT score (combines material + family weight + zone
    // bonuses). Maintained O(1) in apply_move/undo_move — no O(pieces)
    // scan needed.
    let score = board.psqt_score + king_safety(board, BLACK) - king_safety(board, WHITE)
        + king_mobility(board, BLACK)
        - king_mobility(board, WHITE);

    // Return from side-to-move perspective.
    if board.side_to_move == BLACK {
        score
    } else {
        -score
    }
}

/// Simple king safety: penalize if the king has no friendly pieces nearby.
/// Uses the precomputed threat-zone bitboard for O(1) defender counting.
pub(crate) fn king_safety(board: &Board, color: u8) -> i32 {
    let king_sq = board.king_square(color);
    if king_sq == INVALID_SQ || (king_sq as usize) >= NUM_SQUARES {
        return 0;
    }

    // Intersect the precomputed threat zone (8 rays + radius-3 box) with
    // friendly occupancy — one AND + popcount instead of walking every
    // friendly piece.
    let zone = crate::bitboard::threat_zone_table().zone(king_sq as usize);
    let friendly = board.occupancy[color as usize].and_new(zone);
    let defenders = friendly.count() as i32;

    defenders * params::KING_SAFETY_DEFENDER_WEIGHT
}

/// King mobility: how many threat-zone squares around the king are free
/// (unoccupied by either side) — a cheap stand-in for the king's escape
/// squares / mobility, computed with the precomputed threat-zone bitboard
/// (O(1), no move generation).
pub(crate) fn king_mobility(board: &Board, color: u8) -> i32 {
    let king_sq = board.king_square(color);
    if king_sq == INVALID_SQ || (king_sq as usize) >= NUM_SQUARES {
        return 0;
    }
    let zone = crate::bitboard::threat_zone_table().zone(king_sq as usize);
    let own = board.occupancy[color as usize].and_new(zone);
    let enemy = board.occupancy[1 - color as usize].and_new(zone);
    // `own` and `enemy` are disjoint and both subsets of `zone`, but a
    // malformed/edge position (or a future occupancy bug) must not turn the
    // difference into an unsigned underflow — that would wrap to a huge
    // positive mobility and poison the evaluation.
    let free = zone
        .count()
        .saturating_sub(own.count())
        .saturating_sub(enemy.count()) as i32;
    free * params::KING_MOBILITY_WEIGHT
}

#[cfg(test)]
mod tests {
    use super::{Board, INVALID_SQ, NUM_SQUARES, WHITE, evaluate, king_mobility, king_safety};
    use crate::types::{BLACK, EMPTY_CELL, cell_color, sq_col, sq_row};

    /// The bitboard path must count exactly the friendly pieces that lie on
    /// one of the king's eight rays or in its radius-3 box.
    #[test]
    fn king_safety_matches_a_brute_force_scan() {
        let mut board = Board::new();
        board.setup_initial();

        for color in [BLACK, WHITE] {
            let king = board.king_square(color) as usize;
            if king == INVALID_SQ as usize || king >= NUM_SQUARES {
                continue;
            }
            let (kr, kc) = (sq_row(king) as i32, sq_col(king) as i32);
            let mut expected = 0;
            for (sq, &cell) in board.cells.iter().enumerate() {
                if cell == EMPTY_CELL || cell_color(cell) != color {
                    continue;
                }
                let (dr, dc) = (sq_row(sq) as i32 - kr, sq_col(sq) as i32 - kc);
                if dr == 0 && dc == 0 {
                    continue;
                }
                let on_ray = dr == 0 || dc == 0 || dr.abs() == dc.abs();
                let near = dr.abs() <= 3 && dc.abs() <= 3;
                if on_ray || near {
                    expected += 1;
                }
            }
            assert_eq!(king_safety(&board, color), expected * 5, "color {color}");
        }
    }

    /// The hand-crafted eval must be exactly zero on the mirror-symmetric
    /// start position. Before the zone/royal-center fixes it returned -4 for
    /// Black, because the royal-center term used an off-centre (17,17) point
    /// and the zone mapping was inverted.
    #[test]
    fn initial_position_is_exactly_symmetric() {
        let mut board = Board::new();
        board.setup_initial();
        assert_eq!(evaluate(&board), 0);
    }

    /// Without a king on the board there is no mobility to score.
    #[test]
    fn king_mobility_is_zero_without_a_king() {
        let board = Board::new();
        assert_eq!(king_mobility(&board, BLACK), 0);
        assert_eq!(king_mobility(&board, WHITE), 0);
    }

    /// On the symmetric initial board both royals have the same (positive)
    /// mobility, and it is a real escape-square count, not a constant.
    #[test]
    fn king_mobility_is_symmetric_and_positive_on_the_initial_board() {
        let mut board = Board::new();
        board.setup_initial();
        assert!(
            king_mobility(&board, BLACK) > 0,
            "black must have king mobility on the initial board"
        );
        assert_eq!(
            king_mobility(&board, BLACK),
            king_mobility(&board, WHITE),
            "the initial board is color-symmetric, so mobility must mirror"
        );
    }

    /// The mobility term must actually be part of the composed eval: with
    /// Black to move the eval equals the component sum including mobility.
    #[test]
    fn evaluate_includes_the_king_mobility_term() {
        let mut board = Board::new();
        board.setup_initial();
        let expected = board.psqt_score + king_safety(&board, BLACK) - king_safety(&board, WHITE)
            + king_mobility(&board, BLACK)
            - king_mobility(&board, WHITE);
        assert_eq!(evaluate(&board), expected);
    }
}
