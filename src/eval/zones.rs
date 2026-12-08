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

//! Zone-based positional evaluation.
//!
//! The 36×36 board is divided into four concentric zones from each player's
//! perspective.  Pieces gain bonuses for advancing into enemy territory and
//! penalties for retreating into their own camp.
//!
//! # Performance
//!
//! Uses `classify_fast` (precomputed O(1) table lookup) instead of the
//! full `classify` function with branching logic.

#![allow(dead_code)] // utility/debug API kept intentionally
use crate::board::Board;
use crate::types::{BLACK, BOARD_SIZE, EMPTY_CELL, NUM_SQUARES, cell_piece};

/// Zone index from the perspective of the side to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// Ranks 0–8 (own camp).
    OwnCamp,
    /// Ranks 9–17 (inner field).
    InnerField,
    /// Ranks 18–26 (enemy field).
    EnemyField,
    /// Ranks 27–35 (enemy camp).
    EnemyCamp,
}

impl Zone {
    /// Convert an absolute board rank to a zone for the given color.
    ///
    /// Black starts on rows 24–35 and advances toward row 0, while White
    /// starts on rows 0–11 and advances toward row 35 (see
    /// `Board::setup_initial` and `get_deltas`). `r` is therefore the rank
    /// measured from that color's own back rank — the opposite mapping was
    /// used here before, which rewarded both sides for retreating.
    pub fn from_rank(rank: u8, color: u8) -> Zone {
        let r = if color == BLACK { 35 - rank } else { rank };
        match r {
            0..=8 => Zone::OwnCamp,
            9..=17 => Zone::InnerField,
            18..=26 => Zone::EnemyField,
            _ => Zone::EnemyCamp,
        }
    }

    /// Base bonus for a piece in this zone (from the side-to-move perspective).
    pub fn bonus(self) -> i32 {
        match self {
            Zone::OwnCamp => -10,
            Zone::InnerField => 0,
            Zone::EnemyField => 15,
            Zone::EnemyCamp => 30,
        }
    }
}

/// Zone bonus per family — some families benefit more from advancing.
pub fn zone_family_bonus(zone: Zone, family: crate::eval::families::Family) -> i32 {
    use crate::eval::families::Family;
    let base = zone.bonus();
    match family {
        Family::Royal => 0, // King safety is handled elsewhere
        Family::RangeCap
        | Family::Lion
        | Family::Eagle
        | Family::Dragon
        | Family::Demon
        | Family::Special => base * 2,
        Family::Standard | Family::Slider | Family::Hook => base,
        Family::Stepper | Family::Pawn | Family::Other => base / 2,
    }
}

/// Compute the total zone bonus for a side.
///
/// Uses `classify_fast` (precomputed table) for O(1) family lookup per piece.
pub fn zone_score(board: &Board, color: u8) -> i32 {
    let c = color as usize;
    let mut score = 0;
    for i in 0..board.piece_list_len[c] {
        let sq = board.piece_list[c][i] as usize;
        if sq >= NUM_SQUARES {
            continue;
        }
        let cell = board.cells[sq];
        if cell == EMPTY_CELL {
            continue;
        }
        let piece = cell_piece(cell);
        let rank = (sq / BOARD_SIZE) as u8;
        let zone = Zone::from_rank(rank, color);
        let fam = crate::eval::families::classify_fast(piece);
        score += zone_family_bonus(zone, fam);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::WHITE;

    /// Each side's back rank is in its own camp. Black's back rank is row 35
    /// and White's is row 0 — the two halves of the board must never be
    /// swapped (that inversion rewarded retreating and punished advancing).
    #[test]
    fn back_ranks_are_the_own_camp() {
        assert_eq!(Zone::from_rank(35, BLACK), Zone::OwnCamp);
        assert_eq!(Zone::from_rank(0, WHITE), Zone::OwnCamp);
    }

    /// The far ranks are the enemy camp for the side advancing into them.
    #[test]
    fn far_ranks_are_the_enemy_camp() {
        assert_eq!(Zone::from_rank(0, BLACK), Zone::EnemyCamp);
        assert_eq!(Zone::from_rank(35, WHITE), Zone::EnemyCamp);
    }

    /// Advancing (toward the opponent) must move a piece through the zones in
    /// the same order for both colors, and the bonus must increase.
    #[test]
    fn advancing_increases_the_zone_bonus_for_both_colors() {
        let black_ranks = [35u8, 26, 17, 8, 0];
        let white_ranks = [0u8, 9, 18, 27, 35];
        let black: Vec<i32> = black_ranks
            .iter()
            .map(|&rank| Zone::from_rank(rank, BLACK).bonus())
            .collect();
        let white: Vec<i32> = white_ranks
            .iter()
            .map(|&rank| Zone::from_rank(rank, WHITE).bonus())
            .collect();

        assert_eq!(black, vec![-10, 0, 15, 30, 30]);
        assert_eq!(white, vec![-10, 0, 15, 30, 30]);
        assert!(black.windows(2).all(|w| w[0] <= w[1]));
        assert!(white.windows(2).all(|w| w[0] <= w[1]));
    }

    /// The zone mapping must be color-symmetric: a square and its 180-degree
    /// rotation belong to the same zone from their own side's perspective.
    #[test]
    fn zones_are_rotationally_symmetric() {
        for rank in 0..36u8 {
            assert_eq!(
                Zone::from_rank(rank, BLACK),
                Zone::from_rank(35 - rank, WHITE),
                "rank {rank} is not symmetric under the 180-degree rotation"
            );
        }
    }
}
