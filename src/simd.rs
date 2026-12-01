//! Runtime CPU-feature detection for the hand-written SIMD paths.
//!
//! `is_x86_feature_detected!` caches the CPUID result in an atomic, so each
//! check is a predictable load plus branch. The module only exists on x86-64:
//! other architectures either have the relevant baseline (NEON on aarch64)
//! or use the portable scalar paths.
#![allow(dead_code)]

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

#[inline]
pub(crate) fn neon() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        true
    }
    #[cfg(target_arch = "arm")]
    {
        false
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "arm")))]
    {
        false
    }
}

#[inline]
pub(crate) fn crc32() -> bool {
    #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
    {
        std::is_x86_feature_detected!("sse4.2")
    }
    #[cfg(target_arch = "aarch64")]
    {
        arm_feature("crc")
    }
    #[cfg(target_arch = "arm")]
    {
        arm_feature("crc")
    }
    #[cfg(not(any(
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "aarch64",
        target_arch = "arm"
    )))]
    {
        false
    }
}

#[inline]
pub(crate) fn arm_feature(name: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(cpu) = std::fs::read_to_string("/proc/cpuinfo") {
            return cpu.lines().any(|line| {
                let feature_line = line.starts_with("Features") || line.starts_with("flags");
                feature_line
                    && line.split_whitespace().any(|feature| {
                        feature.eq_ignore_ascii_case(name)
                            || feature.eq_ignore_ascii_case(&name.replace('-', "_"))
                    })
            });
        }
    }
    cfg!(target_feature = "neon") && name.eq_ignore_ascii_case("neon")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn sse42() -> bool {
    std::is_x86_feature_detected!("sse4.2")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn aesni() -> bool {
    std::is_x86_feature_detected!("aes")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn sha_ext() -> bool {
    std::is_x86_feature_detected!("sha")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn bmi1() -> bool {
    std::is_x86_feature_detected!("bmi1")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn bmi2() -> bool {
    std::is_x86_feature_detected!("bmi2")
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
#[inline]
pub(crate) fn fma() -> bool {
    std::is_x86_feature_detected!("fma")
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
#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
pub(crate) fn sse41() -> bool {
    allows("sse4.1") && std::is_x86_feature_detected!("sse4.1")
}

/// SSE3 (128-bit paths, including LDDQU unaligned loads).
#[inline]
#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
pub(crate) fn sse3() -> bool {
    allows("sse3") && std::is_x86_feature_detected!("sse3")
}

/// SSE2, the mandatory SIMD baseline for x86-64.
#[inline]
#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
pub(crate) fn sse2() -> bool {
    allows("sse2") && std::is_x86_feature_detected!("sse2")
}

/// POPCNT scalar instruction.
#[inline]
#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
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
