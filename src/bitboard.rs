#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_lossless
)]
// The integer/float casts above are intentionally allowed: every cast in this
// module operates on provably-bounded values (square indices < 1296, direction
// indices 0..7), so truncation/sign/wrap warnings would only produce noise.

//! Wide bitboard for the 36×36 board.
//!
//! 36×36 = 1,296 squares. Each bitboard is 21 `u64`s = 168 bytes.
//!
//! This type is deliberately small: it backs the per-color **occupancy** used
//! by the hand-crafted king-safety term and the precomputed **threat-zone**
//! table. Move generation does not use it — `attack`/`movegen` walk the piece
//! lists and `Board::cells` with precomputed ray/jump tables.

use crate::types::{BOARD_SIZE, DIR_DC, DIR_DR, NUM_DIRS, NUM_SQUARES, sq_col, sq_row};

/// Number of u64 words needed to represent 1,296 squares.
pub const U64_COUNT: usize = NUM_SQUARES.div_ceil(64); // 21

/// A bitboard for the 36×36 board, stored as 21 consecutive u64 words.
/// Total size: 168 bytes.
#[derive(Clone, Copy)]
pub struct Bitboard1296 {
    pub words: [u64; U64_COUNT],
}

impl Bitboard1296 {
    /// Create an empty bitboard.
    pub const fn new() -> Self {
        Bitboard1296 {
            words: [0u64; U64_COUNT],
        }
    }

    /// Set a square (usize version).
    pub fn set_usize(&mut self, sq: usize) {
        let word = sq >> 6;
        self.words[word] |= 1u64 << (sq & 63);
    }

    /// Clear a square (usize version).
    pub fn clear_usize(&mut self, sq: usize) {
        let word = sq >> 6;
        self.words[word] &= !(1u64 << (sq & 63));
    }

    /// Bitwise AND with another bitboard, store in self.
    pub fn and(&mut self, other: &Bitboard1296) {
        for i in 0..U64_COUNT {
            self.words[i] &= other.words[i];
        }
    }

    /// Return a new bitboard that is the AND of self and other.
    pub fn and_new(&self, other: &Bitboard1296) -> Bitboard1296 {
        let mut result = *self;
        result.and(other);
        result
    }

    /// Count the number of set bits.
    pub fn count(&self) -> u32 {
        self.words.iter().map(|&w| w.count_ones()).sum()
    }
}

/// For each square, the union of:
/// - all 8 full-length rays from that square (slides, hooks, range-capture —
///   anything that travels in a straight line), and
/// - the radius-3 box around it (jumps, area moves and igui use at most 3).
///
/// `eval::king_safety` intersects this zone with the friendly occupancy and
/// popcounts the result, turning the defender count into one AND + popcount.
pub struct ThreatZoneTable {
    pub zones: Vec<Bitboard1296>,
}

impl ThreatZoneTable {
    pub fn new() -> Self {
        let mut zones = Vec::with_capacity(NUM_SQUARES);
        for sq in 0..NUM_SQUARES {
            let mut bb = Bitboard1296::new();
            let r = sq_row(sq) as i32;
            let c = sq_col(sq) as i32;

            // 8 full rays (direction is irrelevant for the union).
            for dir in 0..NUM_DIRS {
                let dr = DIR_DR[dir];
                let dc = DIR_DC[dir];
                let mut cr = r + dr;
                let mut cc = c + dc;
                while cr >= 0 && cr < BOARD_SIZE as i32 && cc >= 0 && cc < BOARD_SIZE as i32 {
                    bb.set_usize((cr as usize) * BOARD_SIZE + (cc as usize));
                    cr += dr;
                    cc += dc;
                }
            }

            // Radius-3 box (covers jumps/area/igui).
            for dr in -3i32..=3 {
                for dc in -3i32..=3 {
                    if dr == 0 && dc == 0 {
                        continue;
                    }
                    let nr = r + dr;
                    let nc = c + dc;
                    if nr >= 0 && nr < BOARD_SIZE as i32 && nc >= 0 && nc < BOARD_SIZE as i32 {
                        bb.set_usize((nr as usize) * BOARD_SIZE + (nc as usize));
                    }
                }
            }

            zones.push(bb);
        }
        ThreatZoneTable { zones }
    }

    pub fn zone(&self, sq: usize) -> &Bitboard1296 {
        &self.zones[sq]
    }
}

use std::sync::OnceLock;
static THREAT_ZONE: OnceLock<ThreatZoneTable> = OnceLock::new();

pub fn threat_zone_table() -> &'static ThreatZoneTable {
    THREAT_ZONE.get_or_init(ThreatZoneTable::new)
}
