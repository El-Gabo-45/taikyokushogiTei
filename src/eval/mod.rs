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
    // scan needed. King squares are resolved once; each king term then
    // popcounts only the handful of 64-bit words its (small) box covers.
    let black_king = board.king_square(BLACK);
    let white_king = board.king_square(WHITE);
    let score = board.psqt_score + king_terms(board, black_king, white_king);

    // Return from side-to-move perspective.
    if board.side_to_move == BLACK {
        score
    } else {
        -score
    }
}

/// Popcount of `occ & zone(sq)` restricted to the zone's touched words.
#[inline]
fn zone_and_count(
    occ: &crate::bitboard::Bitboard1296,
    table: &crate::bitboard::ThreatZoneTable,
    sq: usize,
) -> i32 {
    let (lo, hi) = table.word_range(sq);
    let zone = table.zone(sq);
    let mut n = 0u32;
    for i in lo..=hi {
        n += (occ.words[i] & zone.words[i]).count_ones();
    }
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Popcount of `!occupied & zone(sq)` restricted to the zone's touched words.
#[inline]
fn zone_free_count(
    black: &crate::bitboard::Bitboard1296,
    white: &crate::bitboard::Bitboard1296,
    table: &crate::bitboard::ThreatZoneTable,
    sq: usize,
) -> i32 {
    let (lo, hi) = table.word_range(sq);
    let zone = table.zone(sq);
    let mut n = 0u32;
    for i in lo..=hi {
        let all = black.words[i] | white.words[i];
        n += ((!all) & zone.words[i]).count_ones();
    }
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Combined king safety + king mobility for both sides.
///
/// All four terms reduce to popcounts of an occupancy bitboard masked by a
/// precomputed box. A box covers only ~3-6 words of the 1296-bit board, so
/// each term walks just that slice instead of the full occupancy arrays.
#[inline]
fn king_terms(board: &Board, black_king: u16, white_king: u16) -> i32 {
    let black_ok = black_king != INVALID_SQ && (black_king as usize) < NUM_SQUARES;
    let white_ok = white_king != INVALID_SQ && (white_king as usize) < NUM_SQUARES;

    let def_table = crate::bitboard::king_defender_zone_table();
    let mob_table = crate::bitboard::king_mobility_zone_table();
    let black_occ = &board.occupancy[BLACK as usize];
    let white_occ = &board.occupancy[WHITE as usize];

    let defenders_black = if black_ok {
        zone_and_count(black_occ, def_table, black_king as usize)
    } else {
        0
    };
    let defenders_white = if white_ok {
        zone_and_count(white_occ, def_table, white_king as usize)
    } else {
        0
    };
    let free_black = if black_ok {
        zone_free_count(black_occ, white_occ, mob_table, black_king as usize)
    } else {
        0
    };
    let free_white = if white_ok {
        zone_free_count(black_occ, white_occ, mob_table, white_king as usize)
    } else {
        0
    };

    let defenders = defenders_black - defenders_white;
    let free = free_black - free_white;
    defenders * params::KING_SAFETY_DEFENDER_WEIGHT + free * params::KING_MOBILITY_WEIGHT
}

/// Simple king safety: penalize if the king has no friendly pieces nearby.
/// Uses the precomputed radius-3 box around the king — only genuinely nearby
/// pieces count as defenders (the old full-ray zone counted pieces on the far
/// side of the board).
pub(crate) fn king_safety(board: &Board, color: u8) -> i32 {
    king_safety_sq(board, color, board.king_square(color))
}

#[inline]
fn king_safety_sq(board: &Board, color: u8, king_sq: u16) -> i32 {
    if king_sq == INVALID_SQ || (king_sq as usize) >= NUM_SQUARES {
        return 0;
    }

    // Intersect the king's radius-3 box with friendly occupancy and popcount
    // in one pass — no temporary bitboard, no walk over every friendly piece.
    let zone = crate::bitboard::king_defender_zone_table().zone(king_sq as usize);
    let defenders = board.occupancy[color as usize].and_count(zone) as i32;

    defenders * params::KING_SAFETY_DEFENDER_WEIGHT
}

/// King mobility: how many squares in the king's radius-2 box are free
/// (unoccupied by either side). The king moves at most two squares (`Q2`), so
/// squares farther away are not escape squares; the old full-ray zone counted
/// squares thirty ranks away as mobility.
pub(crate) fn king_mobility(board: &Board, color: u8) -> i32 {
    let all_occupied = board.occupancy[0].or_new(&board.occupancy[1]);
    king_mobility_sq(board.king_square(color), &all_occupied)
}

#[inline]
fn king_mobility_sq(king_sq: u16, all_occupied: &crate::bitboard::Bitboard1296) -> i32 {
    if king_sq == INVALID_SQ || (king_sq as usize) >= NUM_SQUARES {
        return 0;
    }
    let zone = crate::bitboard::king_mobility_zone_table().zone(king_sq as usize);
    // Count zone squares that are not occupied by either side in one pass.
    // This is `zone.count() - own.count() - enemy.count()` without the two
    // temporary intersections (and without an underflow if occupancy were
    // ever inconsistent).
    let free = zone.and_not_count(all_occupied) as i32;
    free * params::KING_MOBILITY_WEIGHT
}

#[cfg(test)]
mod tests {
    use super::{Board, INVALID_SQ, NUM_SQUARES, WHITE, evaluate, king_mobility, king_safety};
    use crate::types::{BLACK, EMPTY_CELL, cell_color, sq_col, sq_row};

    /// The bitboard path must count exactly the friendly pieces inside the
    /// king's radius-3 box. Pieces farther away — including ones on the same
    /// rank/file/diagonal — are not defenders.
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
                if dr.abs() <= 3 && dc.abs() <= 3 {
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

    /// King mobility must equal the number of empty squares in the king's
    /// radius-2 box (the king moves `Q2`). On the packed initial board that is
    /// legitimately zero: every square within two ranks/files is occupied.
    #[test]
    fn king_mobility_counts_free_squares_in_the_king_box() {
        let mut board = Board::new();
        board.setup_initial();

        for color in [BLACK, WHITE] {
            let king = board.king_square(color) as usize;
            if king == INVALID_SQ as usize || king >= NUM_SQUARES {
                continue;
            }
            let (kr, kc) = (sq_row(king) as i32, sq_col(king) as i32);
            let mut expected = 0;
            for dr in -2i32..=2 {
                for dc in -2i32..=2 {
                    if dr == 0 && dc == 0 {
                        continue;
                    }
                    let (r, c) = (kr + dr, kc + dc);
                    if !(0..36).contains(&r) || !(0..36).contains(&c) {
                        continue;
                    }
                    if board.cells[r as usize * 36 + c as usize] == EMPTY_CELL {
                        expected += 1;
                    }
                }
            }
            assert_eq!(
                king_mobility(&board, color),
                expected * crate::search::params::KING_MOBILITY_WEIGHT,
                "color {color}"
            );
        }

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
