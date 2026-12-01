//! Runtime CPU-feature detection for the hand-written SIMD paths.
//!
//! `is_x86_feature_detected!` caches the CPUID result in an atomic, so each
//! check is a predictable load plus branch. The module only exists on x86-64:
//! other architectures either have the relevant baseline (NEON on aarch64)
//! or use the portable scalar paths.

use std::sync::OnceLock;

fn forced_backend() -> Option<&'static str> {
    static FORCE: OnceLock<Option<&'static str>> = OnceLock::new();
    *FORCE.get_or_init(|| match std::env::var("SIMD_FORCE").ok().as_deref() {
        Some("scalar") => Some("scalar"),
        Some("sse2") => Some("sse2"),
        Some("sse3") => Some("sse3"),
        Some("sse4.1" | "sse41") => Some("sse4.1"),
        Some("avx") => Some("avx"),
        Some("avx2") => Some("avx2"),
        Some("avx512") => Some("avx512"),
        _ => None,
    })
}

#[inline]
fn allows(name: &str) -> bool {
    forced_backend().is_none_or(|forced| forced == name)
}

/// AVX-512 foundation plus byte/word ops (needed by the forward pass).
///
/// The pair is deliberate: Xeon Phi-era AVX-512F CPUs lack `avx512bw`, and
/// the NNUE code processes `i8`/`i16` lanes.
#[inline]
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx512() -> bool {
    allows("avx512")
        && std::is_x86_feature_detected!("avx512f")
        && std::is_x86_feature_detected!("avx512bw")
}

/// AVX2 (256-bit integer ops).
#[inline]
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx2() -> bool {
    allows("avx2") && std::is_x86_feature_detected!("avx2")
}

/// Plain AVX (VEX encoding, 256-bit float; SSE4.1 integer ops are implied).
#[inline]
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx() -> bool {
    allows("avx") && std::is_x86_feature_detected!("avx")
}

/// SSE4.1 (128-bit integer widening/add/subtract used by the NNUE fallback).
#[inline]
pub(crate) fn sse41() -> bool {
    allows("sse4.1") && std::is_x86_feature_detected!("sse4.1")
}

/// SSE3 (128-bit paths, including LDDQU unaligned loads).
#[inline]
pub(crate) fn sse3() -> bool {
    allows("sse3") && std::is_x86_feature_detected!("sse3")
}

/// SSE2, the mandatory SIMD baseline for x86-64.
#[inline]
pub(crate) fn sse2() -> bool {
    allows("sse2") && std::is_x86_feature_detected!("sse2")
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
#[cfg(target_arch = "x86_64")]
pub(crate) fn avx512_vpopcntdq() -> bool {
    std::is_x86_feature_detected!("avx512vpopcntdq")
}
