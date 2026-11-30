//! Runtime CPU-feature detection for the hand-written SIMD paths.
//!
//! `is_x86_feature_detected!` caches the CPUID result in an atomic, so each
//! check is a predictable load plus branch. The module only exists on x86-64:
//! other architectures either have the relevant baseline (NEON on aarch64)
//! or use the portable scalar paths.

/// AVX-512 foundation plus byte/word ops (needed by the forward pass).
///
/// The pair is deliberate: Xeon Phi-era AVX-512F CPUs lack `avx512bw`, and
/// the NNUE code processes `i8`/`i16` lanes.
#[inline]
pub(crate) fn avx512() -> bool {
    std::is_x86_feature_detected!("avx512f") && std::is_x86_feature_detected!("avx512bw")
}

/// AVX2 (256-bit integer ops).
#[inline]
pub(crate) fn avx2() -> bool {
    std::is_x86_feature_detected!("avx2")
}

/// Plain AVX (VEX encoding, 256-bit float; SSE4.1 integer ops are implied).
#[inline]
pub(crate) fn avx() -> bool {
    std::is_x86_feature_detected!("avx")
}

/// SSE4.1 (128-bit integer widening/add/subtract used by the NNUE fallback).
#[inline]
pub(crate) fn sse41() -> bool {
    std::is_x86_feature_detected!("sse4.1")
}

/// POPCNT scalar instruction.
#[inline]
pub(crate) fn popcnt() -> bool {
    std::is_x86_feature_detected!("popcnt")
}

/// AVX-512 vector popcount (`vpopcntq`, Ice Lake and later).
///
/// This is a separate extension from AVX-512F/BW, so it needs its own check;
/// the bitboard `count` path falls back to scalar POPCNT when it is absent.
#[inline]
pub(crate) fn avx512_vpopcntdq() -> bool {
    std::is_x86_feature_detected!("avx512vpopcntdq")
}
