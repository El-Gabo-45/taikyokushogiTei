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
//! by the hand-crafted king-safety and king-mobility terms and their
//! precomputed **defender/mobility box** tables. Move generation does not use
//! it — `attack`/`movegen` walk the piece lists and `Board::cells` with
//! precomputed ray/jump tables.

use crate::types::{BOARD_SIZE, NUM_SQUARES, sq_col, sq_row};

/// Number of u64 words needed to represent 1,296 squares.
pub const U64_COUNT: usize = NUM_SQUARES.div_ceil(64); // 21

/// A bitboard for the 36×36 board, stored as 21 consecutive u64 words.
/// Total size: 168 bytes.
#[derive(Clone, Copy)]
#[repr(C, align(64))]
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
        #[cfg(target_arch = "aarch64")]
        if crate::simd::neon() {
            unsafe { self.and_neon_aarch64(other) };
            return;
        }
        #[cfg(target_arch = "arm")]
        if crate::simd::neon() {
            unsafe { self.and_neon_arm(other) };
            return;
        }
        #[cfg(target_arch = "x86")]
        {
            if crate::simd::sse41() {
                unsafe { self.and_sse41_x86(other) };
                return;
            }
            if crate::simd::sse3() {
                unsafe { self.and_sse3_x86(other) };
                return;
            }
            if crate::simd::sse2() {
                unsafe { self.and_sse2_x86(other) };
                return;
            }
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx512() {
            // SAFETY: `crate::simd::avx512` checked the CPU at runtime.
            unsafe { self.and_avx512(other) };
            return;
        }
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
        #[cfg(target_arch = "x86_64")]
        if crate::simd::sse41() {
            // SAFETY: `crate::simd::sse41` checked the CPU at runtime.
            unsafe { self.and_sse41(other) };
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::sse2() {
            // SAFETY: `crate::simd::sse2` checked the CPU at runtime.
            unsafe { self.and_sse2(other) };
            return;
        }
        for i in 0..U64_COUNT {
            self.words[i] &= other.words[i];
        }
    }

    /// AVX-512 build of [`and`](Self::and): 2 × `__m512i` plus a five-word
    /// tail.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX-512F.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx512f")]
    unsafe fn and_avx512(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{
            __m512i, _mm512_and_si512, _mm512_loadu_si512, _mm512_storeu_si512,
        };

        let words = U64_COUNT - U64_COUNT % 8;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 8 <= words <= U64_COUNT`; unaligned accesses are
            // used because the type has no 64-byte alignment guarantee.
            unsafe {
                let a = _mm512_loadu_si512(std::ptr::from_ref(self).cast::<__m512i>().add((i) / 8));
                let b =
                    _mm512_loadu_si512(std::ptr::from_ref(other).cast::<__m512i>().add((i) / 8));
                _mm512_storeu_si512(
                    std::ptr::from_mut(self).cast::<__m512i>().add((i) / 8),
                    _mm512_and_si512(a, b),
                );
            }
            i += 8;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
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
                let a = _mm256_loadu_si256(std::ptr::from_ref(self).cast::<__m256i>().add((i) / 4));
                let b =
                    _mm256_loadu_si256(std::ptr::from_ref(other).cast::<__m256i>().add((i) / 4));
                _mm256_storeu_si256(
                    std::ptr::from_mut(self).cast::<__m256i>().add((i) / 4),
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
    unsafe fn and_avx(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{_mm256_and_ps, _mm256_loadu_ps, _mm256_storeu_ps};

        let words = U64_COUNT - U64_COUNT % 4;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 4 <= words <= U64_COUNT`, so both reads and the
            // write stay inside the arrays.
            unsafe {
                let a = _mm256_loadu_ps(std::ptr::from_ref(self).cast::<f32>().add((i) * 2));
                let b = _mm256_loadu_ps(std::ptr::from_ref(other).cast::<f32>().add((i) * 2));
                _mm256_storeu_ps(
                    std::ptr::from_mut(self).cast::<f32>().add((i) * 2),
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

    /// SSE4.1 build of [`and`](Self::and): ten 128-bit pairs plus one tail.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse4.1")]
    unsafe fn and_sse41(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};

        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = _mm_loadu_si128(std::ptr::from_ref(self).cast::<__m128i>().add((i) / 2));
                let b = _mm_loadu_si128(std::ptr::from_ref(other).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(self).cast::<__m128i>().add((i) / 2),
                    _mm_and_si128(a, b),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    /// SSE2 build of [`and`](Self::and), available on every x86-64 CPU.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse2")]
    unsafe fn and_sse2(&mut self, other: &Bitboard1296) {
        use core::arch::x86_64::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};

        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = _mm_loadu_si128(std::ptr::from_ref(self).cast::<__m128i>().add((i) / 2));
                let b = _mm_loadu_si128(std::ptr::from_ref(other).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(self).cast::<__m128i>().add((i) / 2),
                    _mm_and_si128(a, b),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse4.1")]
    unsafe fn and_sse41_x86(&mut self, other: &Bitboard1296) {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = _mm_loadu_si128(std::ptr::from_ref(self).cast::<__m128i>().add((i) / 2));
                let b = _mm_loadu_si128(std::ptr::from_ref(other).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(self).cast::<__m128i>().add((i) / 2),
                    _mm_and_si128(a, b),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse2")]
    unsafe fn and_sse2_x86(&mut self, other: &Bitboard1296) {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = _mm_loadu_si128(std::ptr::from_ref(self).cast::<__m128i>().add((i) / 2));
                let b = _mm_loadu_si128(std::ptr::from_ref(other).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(self).cast::<__m128i>().add((i) / 2),
                    _mm_and_si128(a, b),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn and_neon_aarch64(&mut self, other: &Bitboard1296) {
        use core::arch::aarch64::{vandq_u64, vld1q_u64, vst1q_u64};
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = vld1q_u64(self.words.as_ptr().add(i));
                let b = vld1q_u64(other.words.as_ptr().add(i));
                vst1q_u64(self.words.as_mut_ptr().add(i), vandq_u64(a, b));
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    #[cfg(target_arch = "arm")]
    unsafe fn and_neon_arm(&mut self, other: &Bitboard1296) {
        let mut word = 0;
        while word < U64_COUNT {
            self.words[word] &= other.words[word];
            word += 1;
        }
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse3")]
    unsafe fn and_sse3_x86(&mut self, other: &Bitboard1296) {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_lddqu_si128, _mm_storeu_si128};
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let a = _mm_lddqu_si128(std::ptr::from_ref(self).cast::<__m128i>().add((i) / 2));
                let b = _mm_lddqu_si128(std::ptr::from_ref(other).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(self).cast::<__m128i>().add((i) / 2),
                    _mm_and_si128(a, b),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            self.words[i] &= other.words[i];
            i += 1;
        }
    }

    /// Return a new bitboard that is the OR of self and other.
    ///
    /// Used to build the combined occupancy once per evaluation so the king
    /// mobility term can count free squares with a single pass instead of
    /// materialising two per-colour intersections.
    #[inline]
    pub fn or_new(&self, other: &Bitboard1296) -> Bitboard1296 {
        let mut out = Bitboard1296::new();
        for i in 0..U64_COUNT {
            out.words[i] = self.words[i] | other.words[i];
        }
        out
    }

    /// Popcount of `self & other`, without materialising the intersection.
    ///
    /// One pass loads both words, ANDs them and counts the set bits, instead
    /// of writing a temporary bitboard (`and_new`) and reading it back for
    /// `count()`. `king_safety` calls this on every static evaluation.
    #[inline]
    pub fn and_count(&self, other: &Bitboard1296) -> u32 {
        let mut total = 0u32;
        for i in 0..U64_COUNT {
            total += (self.words[i] & other.words[i]).count_ones();
        }
        total
    }

    /// Popcount of `self & !other`, without materialising the result.
    ///
    /// `king_mobility` uses this to count the squares of a king's zone that
    /// are free (not occupied by either side) in one pass.
    #[inline]
    pub fn and_not_count(&self, other: &Bitboard1296) -> u32 {
        let mut total = 0u32;
        for i in 0..U64_COUNT {
            total += (self.words[i] & !other.words[i]).count_ones();
        }
        total
    }

    /// Return a new bitboard that is the AND of self and other.
    ///
    /// This writes straight into the result instead of copying `self` and
    /// then AND-ing in place: the fused form touches each word once, which
    /// matters because `king_safety` calls it twice per static evaluation.
    pub fn and_new(&self, other: &Bitboard1296) -> Bitboard1296 {
        #[cfg(target_arch = "aarch64")]
        if crate::simd::neon() {
            return unsafe { Self::and_new_neon_aarch64(self, other) };
        }
        #[cfg(target_arch = "arm")]
        if crate::simd::neon() {
            return unsafe { Self::and_new_neon_arm(self, other) };
        }
        #[cfg(target_arch = "x86")]
        if crate::simd::sse41() {
            return unsafe { Self::and_new_sse41_x86(self, other) };
        }
        #[cfg(target_arch = "x86")]
        if crate::simd::sse3() {
            return unsafe { Self::and_new_sse3_x86(self, other) };
        }
        #[cfg(target_arch = "x86")]
        if crate::simd::sse2() {
            return unsafe { Self::and_new_sse2_x86(self, other) };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx512() {
            // SAFETY: `crate::simd::avx512` checked the CPU at runtime.
            return unsafe { Self::and_new_avx512(self, other) };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx2() {
            // SAFETY: `crate::simd::avx2` checked the CPU at runtime.
            return unsafe { Self::and_new_avx2(self, other) };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx() {
            // SAFETY: `crate::simd::avx` checked the CPU at runtime.
            return unsafe { Self::and_new_avx(self, other) };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::sse41() {
            // SAFETY: `crate::simd::sse41` checked the CPU at runtime.
            return unsafe { Self::and_new_sse41(self, other) };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::sse2() {
            // SAFETY: `crate::simd::sse2` checked the CPU at runtime.
            return unsafe { Self::and_new_sse2(self, other) };
        }
        let mut result = Bitboard1296::new();
        for i in 0..U64_COUNT {
            result.words[i] = self.words[i] & other.words[i];
        }
        result
    }

    /// AVX-512 build of [`and_new`](Self::and_new).
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX-512F.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx512f")]
    unsafe fn and_new_avx512(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86_64::{
            __m512i, _mm512_and_si512, _mm512_loadu_si512, _mm512_storeu_si512,
        };

        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 8;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 8 <= words <= U64_COUNT`; unaligned accesses are
            // used because the type has no 64-byte alignment guarantee.
            unsafe {
                let va = _mm512_loadu_si512(std::ptr::from_ref(a).cast::<__m512i>().add((i) / 8));
                let vb = _mm512_loadu_si512(std::ptr::from_ref(b).cast::<__m512i>().add((i) / 8));
                _mm512_storeu_si512(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m512i>()
                        .add((i) / 8),
                    _mm512_and_si512(va, vb),
                );
            }
            i += 8;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    /// AVX2 build of [`and_new`](Self::and_new): reads both inputs once and
    /// writes the result, with no intermediate copy of `self`.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX2.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn and_new_avx2(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86_64::{
            __m256i, _mm256_and_si256, _mm256_loadu_si256, _mm256_storeu_si256,
        };

        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 4;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 4 <= words <= U64_COUNT`; unaligned accesses are
            // used because the type has no 32-byte alignment guarantee.
            unsafe {
                let va = _mm256_loadu_si256(std::ptr::from_ref(a).cast::<__m256i>().add((i) / 4));
                let vb = _mm256_loadu_si256(std::ptr::from_ref(b).cast::<__m256i>().add((i) / 4));
                _mm256_storeu_si256(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m256i>()
                        .add((i) / 4),
                    _mm256_and_si256(va, vb),
                );
            }
            i += 4;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    /// AVX1 build of [`and_new`](Self::and_new), using bitwise `vandps`.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx")]
    unsafe fn and_new_avx(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86_64::{_mm256_and_ps, _mm256_loadu_ps, _mm256_storeu_ps};

        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 4;
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 4 <= words <= U64_COUNT`; the `f32` reinterpret is
            // deliberate, as `vandps` is the AVX1 way to do a 256-bit AND.
            unsafe {
                let va = _mm256_loadu_ps(std::ptr::from_ref(a).cast::<f32>().add((i) * 2));
                let vb = _mm256_loadu_ps(std::ptr::from_ref(b).cast::<f32>().add((i) * 2));
                _mm256_storeu_ps(
                    std::ptr::from_mut(&mut result).cast::<f32>().add((i) * 2),
                    _mm256_and_ps(va, vb),
                );
            }
            i += 4;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    /// SSE4.1 build of [`and_new`](Self::and_new).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse4.1")]
    unsafe fn and_new_sse41(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86_64::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};

        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let va = _mm_loadu_si128(std::ptr::from_ref(a).cast::<__m128i>().add((i) / 2));
                let vb = _mm_loadu_si128(std::ptr::from_ref(b).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m128i>()
                        .add((i) / 2),
                    _mm_and_si128(va, vb),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    /// SSE2 build of [`and_new`](Self::and_new).
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse2")]
    unsafe fn and_new_sse2(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86_64::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};

        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let va = _mm_loadu_si128(std::ptr::from_ref(a).cast::<__m128i>().add((i) / 2));
                let vb = _mm_loadu_si128(std::ptr::from_ref(b).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m128i>()
                        .add((i) / 2),
                    _mm_and_si128(va, vb),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse4.1")]
    unsafe fn and_new_sse41_x86(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};
        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let va = _mm_loadu_si128(std::ptr::from_ref(a).cast::<__m128i>().add((i) / 2));
                let vb = _mm_loadu_si128(std::ptr::from_ref(b).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m128i>()
                        .add((i) / 2),
                    _mm_and_si128(va, vb),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse2")]
    unsafe fn and_new_sse2_x86(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_loadu_si128, _mm_storeu_si128};
        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let va = _mm_loadu_si128(std::ptr::from_ref(a).cast::<__m128i>().add((i) / 2));
                let vb = _mm_loadu_si128(std::ptr::from_ref(b).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m128i>()
                        .add((i) / 2),
                    _mm_and_si128(va, vb),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn and_new_neon_aarch64(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::aarch64::{vandq_u64, vld1q_u64, vst1q_u64};
        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                vst1q_u64(
                    result.words.as_mut_ptr().add(i),
                    vandq_u64(
                        vld1q_u64(a.words.as_ptr().add(i)),
                        vld1q_u64(b.words.as_ptr().add(i)),
                    ),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    #[cfg(target_arch = "arm")]
    unsafe fn and_new_neon_arm(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        let mut result = Bitboard1296::new();
        let mut word = 0;
        while word < U64_COUNT {
            result.words[word] = a.words[word] & b.words[word];
            word += 1;
        }
        result
    }

    #[cfg(target_arch = "x86")]
    #[target_feature(enable = "sse3")]
    unsafe fn and_new_sse3_x86(a: &Bitboard1296, b: &Bitboard1296) -> Bitboard1296 {
        use core::arch::x86::{__m128i, _mm_and_si128, _mm_lddqu_si128, _mm_storeu_si128};
        let mut result = Bitboard1296::new();
        let words = U64_COUNT - U64_COUNT % 2;
        let mut i = 0;
        while i < words {
            unsafe {
                let va = _mm_lddqu_si128(std::ptr::from_ref(a).cast::<__m128i>().add((i) / 2));
                let vb = _mm_lddqu_si128(std::ptr::from_ref(b).cast::<__m128i>().add((i) / 2));
                _mm_storeu_si128(
                    std::ptr::from_mut(&mut result)
                        .cast::<__m128i>()
                        .add((i) / 2),
                    _mm_and_si128(va, vb),
                );
            }
            i += 2;
        }
        while i < U64_COUNT {
            result.words[i] = a.words[i] & b.words[i];
            i += 1;
        }
        result
    }

    /// Count the number of set bits.
    pub fn count(&self) -> u32 {
        #[cfg(target_arch = "x86")]
        if crate::simd::popcnt() {
            return self.words.iter().map(|&w| w.count_ones()).sum();
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::avx512_vpopcntdq() {
            // SAFETY: `crate::simd::avx512_vpopcntdq` checked the CPU at runtime.
            return unsafe { self.count_avx512() };
        }
        #[cfg(target_arch = "x86_64")]
        if crate::simd::popcnt() {
            // SAFETY: `crate::simd::popcnt` checked the CPU at runtime.
            return unsafe { self.count_popcnt() };
        }
        self.words.iter().map(|&w| w.count_ones()).sum()
    }

    /// AVX-512 build of [`count`](Self::count) using `vpopcntq`: eight words
    /// per instruction.
    ///
    /// # Safety
    ///
    /// The caller must ensure the CPU supports AVX-512F and VPOPCNTDQ.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx512f,avx512vpopcntdq")]
    unsafe fn count_avx512(&self) -> u32 {
        use core::arch::x86_64::{
            __m512i, _mm512_add_epi64, _mm512_loadu_si512, _mm512_popcnt_epi64,
            _mm512_reduce_add_epi64, _mm512_setzero_si512,
        };

        let words = U64_COUNT - U64_COUNT % 8;
        let mut total = _mm512_setzero_si512();
        let mut i = 0;
        while i < words {
            // SAFETY: `i + 8 <= words <= U64_COUNT`, so the load stays inside
            // the array; it is unaligned because the type has no alignment
            // guarantee.
            unsafe {
                let v = _mm512_loadu_si512(std::ptr::from_ref(self).cast::<__m512i>().add((i) / 8));
                total = _mm512_add_epi64(total, _mm512_popcnt_epi64(v));
            }
            i += 8;
        }
        // Each lane counts at most 21 * 64 < 2^32, so the u64 sum fits in u32.
        let mut sum = u32::try_from(_mm512_reduce_add_epi64(total)).unwrap_or(0);
        while i < U64_COUNT {
            sum += self.words[i].count_ones();
            i += 1;
        }
        sum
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

/// Per-square bitboard of "squares considered near this one".
///
/// The table itself is generic; the specific zones are built by
/// [`ThreatZoneTable::boxed`] below. King safety and king mobility each keep
/// their own bounded table: an escape square or defender thirty ranks away is
/// neither, so the old full-ray threat zone was wrong for both terms.
pub struct ThreatZoneTable {
    pub zones: Vec<Bitboard1296>,
    /// Inclusive range of `Bitboard1296::words` indices that each zone touches.
    /// A radius-3 box spans only ~5-6 words of the 1296-bit board, so callers
    /// can popcount just that slice instead of walking all words for every
    /// king term (defender + mobility for both sides).
    word_lo: Vec<u8>,
    word_hi: Vec<u8>,
}

impl ThreatZoneTable {
    /// Build a zone table containing only the Chebyshev `radius` box around
    /// each square (no rays). The king moves at most two squares (`K = Q2`),
    /// so full-board rays are not meaningful mobility or "nearby" defenders.
    fn boxed(radius: i32) -> Self {
        let mut zones = Vec::with_capacity(NUM_SQUARES);
        let mut word_lo = Vec::with_capacity(NUM_SQUARES);
        let mut word_hi = Vec::with_capacity(NUM_SQUARES);
        for sq in 0..NUM_SQUARES {
            let mut bb = Bitboard1296::new();
            let r = sq_row(sq) as i32;
            let c = sq_col(sq) as i32;
            for dr in -radius..=radius {
                for dc in -radius..=radius {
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
            let lo = bb.words.iter().position(|&w| w != 0).unwrap_or(0);
            let hi = bb.words.iter().rposition(|&w| w != 0).unwrap_or(0);
            word_lo.push(lo as u8);
            word_hi.push(hi as u8);
            zones.push(bb);
        }
        ThreatZoneTable {
            zones,
            word_lo,
            word_hi,
        }
    }

    pub fn zone(&self, sq: usize) -> &Bitboard1296 {
        &self.zones[sq]
    }

    /// Inclusive word range touched by `sq`'s zone. Words outside it are zero
    /// in the zone bitboard, so iterating only this slice is exact.
    #[inline]
    pub fn word_range(&self, sq: usize) -> (usize, usize) {
        (self.word_lo[sq] as usize, self.word_hi[sq] as usize)
    }
}

use std::sync::OnceLock;

/// Squares near the king that count as defenders (Chebyshev radius 3).
///
/// `king_safety` used the full threat zone (all 8 rays to the board edge),
/// which counted friendly pieces on the far side of the board as "nearby"
/// defenders. A bounded box is what the term actually means.
static KING_DEFENDER_ZONE: OnceLock<ThreatZoneTable> = OnceLock::new();

pub fn king_defender_zone_table() -> &'static ThreatZoneTable {
    KING_DEFENDER_ZONE.get_or_init(|| ThreatZoneTable::boxed(3))
}

/// King mobility squares: the Chebyshev radius-2 box, matching the king's
/// `Q2` movement. Empty squares beyond two ranks/files are not escape squares.
static KING_MOBILITY_ZONE: OnceLock<ThreatZoneTable> = OnceLock::new();

pub fn king_mobility_zone_table() -> &'static ThreatZoneTable {
    KING_MOBILITY_ZONE.get_or_init(|| ThreatZoneTable::boxed(2))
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
        let got_new = a.and_new(&b);
        for i in 0..super::U64_COUNT {
            assert_eq!(got.words[i], a.words[i] & b.words[i]);
            assert_eq!(got_new.words[i], a.words[i] & b.words[i]);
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
        let fresh = unsafe { Bitboard1296::and_new_avx2(&a, &b) };
        unsafe { vector.and_avx2(&b) };
        for i in 0..U64_COUNT {
            assert_eq!(vector.words[i], a.words[i] & b.words[i], "word {i}");
            assert_eq!(fresh.words[i], a.words[i] & b.words[i], "word {i}");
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
        let fresh = unsafe { Bitboard1296::and_new_avx(&a, &b) };
        unsafe { vector.and_avx(&b) };
        for i in 0..U64_COUNT {
            assert_eq!(vector.words[i], a.words[i] & b.words[i], "word {i}");
            assert_eq!(fresh.words[i], a.words[i] & b.words[i], "word {i}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn sse41_and_matches_the_scalar_path() {
        if !crate::simd::sse41() {
            return;
        }
        let a = sample(0x0123_4567_89AB_CDEF);
        let b = sample(0xFEDC_BA98_7654_3210);
        let mut expected = a;
        for (x, y) in expected.words.iter_mut().zip(b.words) {
            *x &= y;
        }
        let mut actual = a;
        // SAFETY: the test checked SSE4.1 before calling the specialized path.
        unsafe { actual.and_sse41(&b) };
        assert_eq!(actual.words, expected.words);
        // SAFETY: the test checked SSE4.1 before calling the specialized path.
        assert_eq!(
            unsafe { Bitboard1296::and_new_sse41(&a, &b) }.words,
            expected.words
        );
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn sse2_and_matches_the_scalar_path() {
        if !crate::simd::sse2() {
            return;
        }
        let a = sample(0x1357_9BDF_2468_ACE0);
        let b = sample(0x0246_8ACE_1357_9BDF);
        let mut expected = a;
        for (x, y) in expected.words.iter_mut().zip(b.words) {
            *x &= y;
        }
        let mut actual = a;
        // SAFETY: the test checked SSE2 before calling the specialized path.
        unsafe { actual.and_sse2(&b) };
        assert_eq!(actual.words, expected.words);
        // SAFETY: the test checked SSE2 before calling the specialized path.
        assert_eq!(
            unsafe { Bitboard1296::and_new_sse2(&a, &b) }.words,
            expected.words
        );
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx512_and_matches_the_scalar_path() {
        use super::U64_COUNT;
        if !crate::simd::avx512() {
            return;
        }
        let a = sample(8);
        let b = sample(9);
        let mut vector = a;
        // SAFETY: AVX-512F/BW were detected at runtime above.
        let fresh = unsafe { Bitboard1296::and_new_avx512(&a, &b) };
        unsafe { vector.and_avx512(&b) };
        for i in 0..U64_COUNT {
            assert_eq!(vector.words[i], a.words[i] & b.words[i], "word {i}");
            assert_eq!(fresh.words[i], a.words[i] & b.words[i], "word {i}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn avx512_vpopcnt_count_matches_the_scalar_path() {
        if !crate::simd::avx512_vpopcntdq() {
            return;
        }
        for seed in 1..8 {
            let bb = sample(seed);
            // SAFETY: VPOPCNTDQ was detected at runtime above.
            assert_eq!(
                unsafe { bb.count_avx512() },
                naive_count(&bb),
                "seed {seed}"
            );
        }
        assert_eq!(
            // SAFETY: VPOPCNTDQ was detected at runtime above.
            unsafe { Bitboard1296::new().count_avx512() },
            0
        );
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
