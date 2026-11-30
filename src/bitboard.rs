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
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx2() {
            // SAFETY: `crate::simd::avx2` checked the CPU at runtime.
            unsafe { self.and_avx2(other) };
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx() {
            // SAFETY: `crate::simd::avx` checked the CPU at runtime.
            unsafe { self.and_avx(other) };
            return;
        }
        for i in 0..U64_COUNT {
            self.words[i] &= other.words[i];
        }
    }

    /// AVX2 build of [`and`](Self::and): 5 × `__m256i` plus a one-word tail.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX2.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    // The unaligned loads/stores are the whole point: `Bitboard1296` has no
    // 32-byte alignment guarantee, and `_mm256_loadu_*`/`_mm256_storeu_*`
    // are defined to accept unaligned pointers.
    #[allow(clippy::cast_ptr_alignment)]
    unsafe fn and_avx2(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{
            __m256i, _mm256_and_si256, _mm256_loadu_si256, _mm256_storeu_si256,
        };

        let words = U64_COUNT - U64_COUNT % 4;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 4 <= words <= U64_COUNT`, so both reads and the
            // write stay inside the arrays; unaligned loads are used because
            // `Bitboard1296` has no alignment guarantee.
            unsafe {
                let a = _mm256_loadu_si256(self.words.as_ptr().add(i).cast::<__m256i>());
                let b = _mm256_loadu_si256(other.words.as_ptr().add(i).cast::<__m256i>());
                _mm256_storeu_si256(
                    self.words.as_mut_ptr().add(i).cast::<__m256i>(),
                    _mm256_and_si256(a, b),
                );
            }
            i += 4;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    /// AVX1 build of [`and`](Self::and).
    ///
    /// Plain AVX has no 256-bit integer AND, so this uses the bitwise
    /// `vandps` on 32-byte blocks (all `f32` bit patterns are valid, and the
    /// loads never raise FP exceptions). Same 5-vector-plus-tail shape as
    /// the AVX2 build, which still wins when available.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx")]
    // The unaligned loads/stores are deliberate (`Bitboard1296` has no
    // 32-byte alignment guarantee), as is reinterpreting integer words as
    // `f32` for the bitwise `vandps`.
    #[allow(clippy::cast_ptr_alignment)]
    unsafe fn and_avx(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{_mm256_and_ps, _mm256_loadu_ps, _mm256_storeu_ps};

        let words = U64_COUNT - U64_COUNT % 4;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 4 <= words <= U64_COUNT`, so both reads and the
            // write stay inside the arrays.
            unsafe {
                let a = _mm256_loadu_ps(self.words.as_ptr().add(i).cast::<f32>());
                let b = _mm256_loadu_ps(other.words.as_ptr().add(i).cast::<f32>());
                _mm256_storeu_ps(
                    self.words.as_mut_ptr().add(i).cast::<f32>(),
                    _mm256_and_ps(a, b),
                );
            }
            i += 4;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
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
        #[cfg(target_arch = "x86_64")]
        if crate::simd::popcnt() {
            // SAFETY: `crate::simd::popcnt` checked the CPU at runtime.
            return unsafe { self.count_popcnt() };
        }
        self.words.iter().map(|&w| w.count_ones()).sum()
    }

    /// POPCNT build of [`count`](Self::count).
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports the `popcnt` instruction.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "popcnt")]
    unsafe fn count_popcnt(&self) -> u32 {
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

#[cfg(test)]
mod tests {
    use super::Bitboard1296;

    /// Deterministic full-width words, including all-ones and zero runs.
    fn sample(seed: u64) -> Bitboard1296 {
        let mut bb = Bitboard1296::new();
        let mut x = seed | 1;
        for w in &mut bb.words {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *w = x;
        }
        bb
    }

    fn naive_count(bb: &Bitboard1296) -> u32 {
        bb.words.iter().map(|w| w.count_ones()).sum()
    }

    #[test]
    fn dispatched_and_and_count_match_naive_loops() {
        let a = sample(1);
        let b = sample(2);
        let mut got = a;
        got.and(&b);
        for ((g, &x), &y) in got.words.iter().zip(&a.words).zip(&b.words) {
            assert_eq!(*g, x & y);
        }
        assert_eq!(a.count(), naive_count(&a));
        assert_eq!(Bitboard1296::new().count(), 0);
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx2_and_matches_the_scalar_path() {
        use super::U64_COUNT;
        if !std::is_x86_feature_detected!("avx2") {
            return;
        }
        let a = sample(3);
        let b = sample(4);
        let mut vector = a;
        // SAFETY: AVX2 was detected at runtime above.
        unsafe { vector.and_avx2(&b) };
        for i in 0..U64_COUNT {
            assert_eq!(vector.words[i], a.words[i] & b.words[i], "word {i}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx_and_matches_the_scalar_path() {
        use super::U64_COUNT;
        if !std::is_x86_feature_detected!("avx") {
            return;
        }
        let a = sample(6);
        let b = sample(7);
        let mut vector = a;
        // SAFETY: AVX was detected at runtime above.
        unsafe { vector.and_avx(&b) };
        for i in 0..U64_COUNT {
            assert_eq!(vector.words[i], a.words[i] & b.words[i], "word {i}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn popcnt_count_matches_the_scalar_path() {
        if !std::is_x86_feature_detected!("popcnt") {
            return;
        }
        let bb = sample(5);
        // SAFETY: POPCNT was detected at runtime above.
        assert_eq!(unsafe { bb.count_popcnt() }, naive_count(&bb));
    }
}
