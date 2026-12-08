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

//! Piece family classification.
//!
//! Each piece is assigned to one or more families based on its movement
//! pattern and game role.  The evaluation function then works in family
//! space rather than over individual piece IDs.
//!
//! Adding a new piece only requires updating its movement definition; the
//! classification is derived automatically from the movement primitives.
//!
//! # Performance: Precomputed Lookup Tables
//!
//! `classify()` and `family_value()` involve branching logic and string
//! checks (`abbrev.starts_with('+')`) that run for every piece on every
//! `evaluate()` call. With 804 pieces, that's 804× per eval. We precompute
//! the results for all 512 piece types once at startup into static arrays,
//! then use a simple array index — turning O(branches) into O(1) per piece.
//!
//! Reference: "Precomputed tables" is a standard technique in chess engines
//! (Chess Programming Wiki: "Evaluation Functions"). Stockfish uses similar
//! precomputed PSQT (Piece-Square Tables) arrays initialized at startup.

#![allow(dead_code)] // utility/debug API kept intentionally
use crate::pieces;
use crate::types::RANK_ROYAL;
use std::sync::OnceLock;

/// Symbolic family of a piece type.  Pieces can belong to multiple families
/// (e.g. a Lion is both a `Lion` and a `Promoted` family).  The classifier
/// returns the *primary* family — the most strategically relevant one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// K, CP — capture = win.
    Royal,
    /// GG, VG, BG, RO, VD, +FCR — fly over lower-rank pieces.
    RangeCap,
    /// LN, LI, +FFI, +BSP — multi-step area movers with igui.
    Lion,
    /// FE, EL, HF, +GEA, +GHK — Queen + long-range jump combinations.
    Eagle,
    /// DK, DH, RD, GD, RD, BL — half-rook + half-bishop style pieces.
    Dragon,
    /// FR, FT, FO, DM, FI, WA, WD, F — long-range attacker.
    Demon,
    /// Standard pieces: CN, SD, RN, GE, GD, WO.
    Standard,
    /// Long-range sliders: R, B, DH, DK, FH, etc.
    Slider,
    /// Stepping pieces: G, S, C, M, K, CP, etc.
    Stepper,
    /// Pawn-row pieces: P, GB, D, N, L, OC, TG.
    Pawn,
    /// Hook movers: HM, LO, CA, PC.
    Hook,
    /// Range-cap or Lion-iguib only.
    Special,
    /// Fallback when the classifier can't decide.
    Other,
}

impl Family {
    /// Human-readable label (used in logs and analysis).
    pub fn label(self) -> &'static str {
        match self {
            Family::Royal => "Royal",
            Family::RangeCap => "Range-capturer",
            Family::Lion => "Lion (area)",
            Family::Eagle => "Eagle (queen+jump)",
            Family::Dragon => "Dragon (W+B)",
            Family::Demon => "Demon (long-range)",
            Family::Standard => "Standard (B3R)",
            Family::Slider => "Slider",
            Family::Stepper => "Stepper",
            Family::Pawn => "Pawn-rank",
            Family::Hook => "Hook mover",
            Family::Special => "Special",
            Family::Other => "Other",
        }
    }
}

/// Per-family value weight.  The engine's raw `pieces::value` is a baseline;
/// the family weight acts as a multiplier / strategic bias.
///
/// Indexed directly by `Family as usize`, so the entries are in enum order.
/// (The table used to start with an unused dummy entry while still being
/// indexed by `Family as usize`, shifting every family onto its neighbour's
/// weight: royals read 0, `Other` read 60 instead of 15, etc.)
pub const FAMILY_WEIGHT: &[i32] = &[
    100, // Royal
    90,  // RangeCap
    85,  // Lion
    70,  // Eagle
    60,  // Dragon
    50,  // Demon
    45,  // Standard
    30,  // Slider
    25,  // Stepper
    10,  // Pawn
    20,  // Hook
    60,  // Special
    15,  // Other
];

/// Compute the family of a piece type.
///
/// This is the original classification logic. For hot paths (evaluate),
/// use [`classify_fast`] which does an O(1) table lookup instead.
pub fn classify(piece_type: u16) -> Family {
    if piece_type == 0 {
        return Family::Other;
    }
    let m = pieces::movement(piece_type);
    let rank = pieces::rank(piece_type);

    // Royal overrides everything.
    if rank == RANK_ROYAL {
        return Family::Royal;
    }

    // Range capturers.
    if !m.range_capture.is_empty() {
        return Family::RangeCap;
    }

    // Lions (area movers with igui).
    if m.area > 0 && m.igui {
        return Family::Lion;
    }

    // Hook movers.
    if m.hook.is_some() {
        return Family::Hook;
    }

    // Eagles: queen + significant jump capability.
    let queen = m.slides.iter().all(|&(_d, r)| r == 0) && m.slides.len() == 8;
    if queen && !m.jumps.is_empty() {
        return Family::Eagle;
    }

    // Dragons: half-queen (W + B or B + R).
    if m.slides.len() == 4
        && m.jumps.iter().all(|&(r, c)| r.abs() == c.abs())
        && !m.jumps.is_empty()
    {
        return Family::Dragon;
    }

    // Demons: queen + long-range attacks (more than 6 squares in a dir).
    let has_long_slide = m.slides.iter().any(|&(_, r)| r == 0 || r >= 5);
    let wide = m.slides.len() >= 4;
    if has_long_slide && wide {
        return Family::Demon;
    }

    // Standards: B + R combination (a rook + bishop base).
    let has_b = m.slides.iter().any(|&(d, _)| {
        matches!(
            d as usize,
            crate::types::NE | crate::types::SE | crate::types::SW | crate::types::NW
        )
    });
    let has_r = m.slides.iter().any(|&(d, _)| {
        matches!(
            d as usize,
            crate::types::N | crate::types::S | crate::types::E | crate::types::W
        )
    });
    if has_b && has_r {
        return Family::Standard;
    }

    // Sliders vs steppers.
    if m.slides.iter().any(|&(_, r)| r == 0) {
        return Family::Slider;
    }

    // Pawn row.
    // Hard-coded pawn-like pieces: tiny value and forward-only step.
    let max_range = m.slides.iter().map(|&(_, r)| r).max().unwrap_or(0);
    if max_range <= 2 {
        // Check piece name for "Pawn" by value — pawns are < 1500.
        if pieces::value(piece_type) <= 1000 {
            return Family::Pawn;
        }
        return Family::Stepper;
    }

    Family::Other
}

/// Compute the value contribution of a single piece.
///
/// This is the original computation. For hot paths (evaluate), use
/// [`family_value_fast`] which does an O(1) table lookup instead.
pub fn family_value(piece_type: u16) -> i32 {
    let fam = classify(piece_type);
    let weight = FAMILY_WEIGHT[fam as usize];
    // `pieces::value` already stores a promoted form's own (higher) value, so
    // promoting must not multiply it again: the old `PROMOTION_MULT` branch
    // double-counted promotions (e.g. `+FB` was scored as if it were a queen).
    let base = pieces::value(piece_type);

    // Blend the per-piece value and the family weight. The blend is a
    // tunable percentage ([`params::FAMILY_INTERP_WEIGHT`], default 50 = even
    // blend of material value and strategic family bias).
    let w = crate::search::params::FAMILY_INTERP_WEIGHT;
    let fam_val = weight * 50;
    (base * (100 - w) + fam_val * w) / 100
}

// ── Precomputed lookup tables ──────────────────────────────────

static FAMILY_TABLE: OnceLock<[Family; 512]> = OnceLock::new();
static FAMILY_VALUE_TABLE: OnceLock<[i32; 512]> = OnceLock::new();

fn family_table() -> &'static [Family; 512] {
    FAMILY_TABLE.get_or_init(|| {
        let mut table = [Family::Other; 512];
        for pt in 0..512u16 {
            table[pt as usize] = classify(pt);
        }
        table
    })
}

fn family_value_table() -> &'static [i32; 512] {
    FAMILY_VALUE_TABLE.get_or_init(|| {
        let mut table = [0i32; 512];
        for pt in 0..512u16 {
            table[pt as usize] = family_value(pt);
        }
        table
    })
}

/// Maximum valid piece type ID (inclusive). Piece IDs are 1-based with
/// `0 = no piece`, so valid piece types are `1..=PIECE_TYPE_COUNT`.
const PIECE_TYPE_COUNT: usize = 301;

/// Fast classify via precomputed table — O(1) lookup.
///
/// Use this in hot paths like `evaluate()` instead of `classify()`.
/// The table is built once on first call (lazy init via `OnceLock`).
///
/// Returns `Family::Other` for out-of-range piece types instead of
/// silently clamping to the last table entry.
#[inline]
pub fn classify_fast(piece_type: u16) -> Family {
    let index = piece_type as usize;
    if index > PIECE_TYPE_COUNT {
        return Family::Other;
    }
    family_table()[index]
}

/// Fast `family_value` via precomputed table — O(1) lookup.
///
/// Use this in hot paths like `evaluate()` instead of `family_value()`.
/// The table is built once on first call (lazy init via `OnceLock`).
///
/// Returns `0` for out-of-range piece types instead of silently
/// clamping to the last table entry.
#[inline]
pub fn family_value_fast(piece_type: u16) -> i32 {
    let index = piece_type as usize;
    if index > PIECE_TYPE_COUNT {
        return 0;
    }
    family_value_table()[index]
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Verify that `classify_fast` matches `classify` for every valid piece type.
    #[test]
    fn test_fast_classification_matches_original() {
        for piece_type in 0..=PIECE_TYPE_COUNT as u16 {
            assert_eq!(
                classify(piece_type),
                classify_fast(piece_type),
                "Mismatch for piece_type {piece_type}"
            );
        }
    }

    /// Verify that `family_value_fast` matches `family_value` for every valid piece type.
    #[test]
    fn test_fast_value_matches_original() {
        for piece_type in 0..=PIECE_TYPE_COUNT as u16 {
            assert_eq!(
                family_value(piece_type),
                family_value_fast(piece_type),
                "Mismatch for piece_type {piece_type}"
            );
        }
    }

    /// The material↔family blend is an even (50/50) interpolation at the
    /// default [`crate::search::params::FAMILY_INTERP_WEIGHT`]; a non-promotable
    /// piece must land exactly on the midpoint of its raw value and its family
    /// weight-scaled value.
    #[test]
    fn test_family_value_blends_material_and_family_half_half() {
        let pawn = crate::pieces::find_by_abbrev("P").unwrap_or(10);
        let family = classify(pawn);
        let scaled = FAMILY_WEIGHT[family as usize] * 50;
        assert_eq!(
            family_value(pawn),
            i32::midpoint(crate::pieces::value(pawn), scaled)
        );
    }

    /// Promoted forms must be scored from their own `value()`: the table
    /// already gives `+X` a strictly higher value than its base, so applying a
    /// second multiplier double-counted the promotion.
    #[test]
    fn promoted_pieces_are_not_double_counted() {
        let promoted = crate::pieces::find_by_abbrev("+FB").unwrap_or(0);
        assert!(promoted != 0, "+FB must exist");
        let family = classify(promoted);
        let scaled = FAMILY_WEIGHT[family as usize] * 50;
        let w = crate::search::params::FAMILY_INTERP_WEIGHT;
        let expected = (crate::pieces::value(promoted) * (100 - w) + scaled * w) / 100;
        assert_eq!(family_value(promoted), expected);
    }

    /// Out-of-range piece types must not panic or return stale data.
    /// `PIECE_TYPE_COUNT` (301) is a valid piece type; 302 and above are not.
    #[test]
    fn test_fast_functions_reject_out_of_range() {
        assert_eq!(classify_fast((PIECE_TYPE_COUNT + 1) as u16), Family::Other);
        assert_eq!(classify_fast(u16::MAX), Family::Other);
        assert_eq!(family_value_fast((PIECE_TYPE_COUNT + 1) as u16), 0);
        assert_eq!(family_value_fast(u16::MAX), 0);
    }

    /// `FAMILY_WEIGHT` must be indexed directly by the `Family` enum. A dummy
    /// entry at index 0 used to shift every family onto its neighbour's weight
    /// (royals read 0, `Other` read 60 instead of 15).
    #[test]
    fn family_weight_is_indexed_by_the_enum() {
        assert_eq!(FAMILY_WEIGHT.len(), Family::Other as usize + 1);
        assert_eq!(FAMILY_WEIGHT[Family::Royal as usize], 100);
        assert_eq!(FAMILY_WEIGHT[Family::RangeCap as usize], 90);
        assert_eq!(FAMILY_WEIGHT[Family::Pawn as usize], 10);
        assert_eq!(FAMILY_WEIGHT[Family::Other as usize], 15);
    }
}
