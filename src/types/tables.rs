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

//! Precomputed lookup tables: ray table, Zobrist hash keys, promotion-zone tables.

use super::constants::{
    BLACK, BOARD_SIZE, DIR_DC, DIR_DR, NUM_DIRS, NUM_SQUARES, PROMO_ZONE_DEPTH, WHITE,
};
use super::square::{sq_col, sq_row};
use std::sync::OnceLock;

// ============================================================================
// Precomputed ray table
// ============================================================================

/// For each (square, direction), the list of squares along that ray.
/// Computed once at init.
pub struct RayTable {
    // meta[sq * 8 + dir] = (start << 8) | len, packed into one word so a ray
    // lookup touches a single cache entry instead of two separate arrays.
    meta: Vec<u32>,
    data: Vec<u16>,
}

impl RayTable {
    pub fn new() -> Self {
        let total = NUM_SQUARES * NUM_DIRS;
        let mut meta = vec![0u32; total];
        let mut data = Vec::with_capacity(total * 18); // avg ~18 squares per ray

        for sq in 0..NUM_SQUARES {
            let r = sq_row(sq) as i32;
            let c = sq_col(sq) as i32;
            for dir in 0..NUM_DIRS {
                let idx = sq * NUM_DIRS + dir;
                let start = data.len() as u32;
                let dr = DIR_DR[dir];
                let dc = DIR_DC[dir];
                let mut cr = r + dr;
                let mut cc = c + dc;
                let mut count = 0u32;
                while cr >= 0 && cr < BOARD_SIZE as i32 && cc >= 0 && cc < BOARD_SIZE as i32 {
                    data.push((cr as usize * BOARD_SIZE + cc as usize) as u16);
                    count += 1;
                    cr += dr;
                    cc += dc;
                }
                meta[idx] = (start << 8) | count;
            }
        }
        RayTable { meta, data }
    }

    /// Get the ray from `sq` in direction `dir`.
    #[inline]
    pub fn ray(&self, sq: usize, dir: usize) -> &[u16] {
        let packed = self.meta[sq * NUM_DIRS + dir];
        let start = (packed >> 8) as usize;
        let len = (packed & 0xFF) as usize;
        debug_assert!(start + len <= self.data.len());
        // SAFETY: `meta` and `data` are built together in `new` and never
        // mutated afterwards, so every packed (start, len) is in range.
        unsafe { self.data.get_unchecked(start..start + len) }
    }

    /// Get ray adjusted for color (Black uses dir directly, White uses opposite).
    #[inline]
    pub fn ray_for_color(&self, sq: usize, dir: usize, color: u8) -> &[u16] {
        if color == BLACK {
            self.ray(sq, dir)
        } else {
            self.ray(sq, (dir + 4) % 8)
        }
    }
}

static RAY_TABLE: OnceLock<RayTable> = OnceLock::new();

/// Get the global ray table (lazily initialized).
pub fn ray_table() -> &'static RayTable {
    RAY_TABLE.get_or_init(RayTable::new)
}

// ============================================================================
// Zobrist hash table
// ============================================================================

pub(crate) struct ZobristTable {
    piece_keys: Vec<[u64; NUM_SQUARES]>,
    side_key: u64,
}

impl ZobristTable {
    /// Key for `pt` on `sq` with `color`.
    #[inline]
    pub(crate) fn piece_key(&self, pt: u16, sq: usize, color: u8) -> u64 {
        let idx = (pt as usize * 2 + color as usize).min(511);
        self.piece_keys[idx][sq]
    }

    #[inline]
    pub(crate) fn side_key(&self) -> u64 {
        self.side_key
    }
}

static ZOBRIST_TABLE: OnceLock<ZobristTable> = OnceLock::new();

/// Resolve the Zobrist table once per caller (see [`crate::eval::psqt::table`]).
#[inline]
pub(crate) fn zobrist_table() -> &'static ZobristTable {
    ZOBRIST_TABLE.get_or_init(|| {
        let mut s: u64 = 0xDEAD_BEEF_CAFE_1234;
        let mut rng = || -> u64 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        };
        // 512 slots: pt*2 + color, covers all piece types + promotions for both sides
        let mut piece_keys = vec![[0u64; NUM_SQUARES]; 512];
        for row in &mut piece_keys {
            for key in row.iter_mut() {
                *key = rng();
            }
        }
        ZobristTable {
            piece_keys,
            side_key: rng(),
        }
    })
}

#[inline]
pub fn zobrist_piece_key(pt: u16, sq: usize, color: u8) -> u64 {
    zobrist_table().piece_key(pt, sq, color)
}

#[inline]
pub fn zobrist_side_key() -> u64 {
    zobrist_table().side_key()
}

// ============================================================================
// Precomputed promotion zone and farthest rank tables
// ============================================================================
//
// These are built at compile time instead of lazily behind a `OnceLock`:
// `in_promo_zone`/`is_farthest_rank` sit on the per-move hot path of
// `add_move` (once or twice for every emitted move), and an atomic
// `get_or_init` load there cost more than the table access itself.
// `const fn` keeps the tables in read-only data and removes the runtime check.

const fn build_promo_zone(color: u8) -> [bool; NUM_SQUARES] {
    let mut table = [false; NUM_SQUARES];
    let first_row = if color == BLACK {
        0
    } else {
        BOARD_SIZE - PROMO_ZONE_DEPTH
    };
    let mut row = first_row;
    while row < first_row + PROMO_ZONE_DEPTH {
        let mut col = 0;
        while col < BOARD_SIZE {
            table[row * BOARD_SIZE + col] = true;
            col += 1;
        }
        row += 1;
    }
    table
}

const fn build_farthest_rank(color: u8) -> [bool; NUM_SQUARES] {
    let mut table = [false; NUM_SQUARES];
    let row = if color == BLACK { 0 } else { BOARD_SIZE - 1 };
    let mut col = 0;
    while col < BOARD_SIZE {
        table[row * BOARD_SIZE + col] = true;
        col += 1;
    }
    table
}

static PROMO_ZONE_TABLES: [[bool; NUM_SQUARES]; 2] =
    [build_promo_zone(BLACK), build_promo_zone(WHITE)];
static FARTHEST_RANK_TABLES: [[bool; NUM_SQUARES]; 2] =
    [build_farthest_rank(BLACK), build_farthest_rank(WHITE)];

/// Check if a square is in the promotion zone for the given color.
/// Black's promotion zone: rows 0..=10 (opponent's side).
/// White's promotion zone: rows 25..=35 (opponent's side).
#[inline]
pub fn in_promo_zone(sq: usize, color: u8) -> bool {
    PROMO_ZONE_TABLES[color as usize][sq]
}

/// Check if a square is the farthest rank for the given color.
/// Black: row 0. White: row 35.
#[inline]
pub fn is_farthest_rank(sq: usize, color: u8) -> bool {
    FARTHEST_RANK_TABLES[color as usize][sq]
}
