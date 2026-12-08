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

//! Tunable search parameters — the single place where every "magic number"
//! of the search lives. Tuning sessions and A/B experiments should only ever
//! touch this file.
//!
//! Grouped by subsystem. Pure helper functions encode margin *formulas* so
//! the gating logic in `pvs`/`qsearch` stays declarative.

use crate::eval::MATE_SCORE;

// ── Move-ordering score ladder ──────────────────────────────────
// Priority: TT move > root hint > royal capture > tactical (MVV-LVA) >
// killers > history+counter.
//
// The top bands must sit ABOVE every possible tactical score: on a 36×36 board
// a range capture can sweep dozens of pieces, so `TACTICAL_BASE_SCORE +
// caps_value * 100` reaches hundreds of millions. When the bands were only a
// few million, a long range capture outranked the TT move and royal captures,
// and the capture beam then pruned the royal capture — the engine would miss a
// forced royal win/loss at shallow depth.
pub const ROOT_HINT_SCORE: i32 = 900_000_000; // previous-iteration best-move bonus
pub const TT_MOVE_SCORE: i32 = 1_000_000_000; // hash move always first
pub const ROYAL_CAPTURE_BONUS: i32 = 700_000_000; // never pruned by the beam
pub const TACTICAL_BASE_SCORE: i32 = 1_000_000;
pub const KILLER1_SCORE: i32 = 90_000;
pub const KILLER2_SCORE: i32 = 80_000;
pub const COUNTER_SCORE: i32 = 70_000;
pub const PROMO_ORDER_BONUS: i32 = 5000;
/// Score threshold below which a capture is skipped in quiescence.
pub const QS_PREFILTER: i32 = -300;

// ── Clock polling ───────────────────────────────────────────────
// Nodes are expensive (~150-200us) on a 1296-square board, so the deadline
// is polled every few dozen nodes; the bitwise AND keeps the check free.
pub const NODES_PER_CLOCK_CHECK: u64 = 63;
pub const NODES_PER_CLOCK_CHECK_QS: u64 = 127;

// ── Mate-score safety gate ──────────────────────────────────────
// Pruning heuristics are disabled when a mate score may be in play.
#[inline]
#[must_use]
pub fn mate_gate_ok(window_edge: i32) -> bool {
    window_edge > -MATE_SCORE + 100
}

/// Scores within this distance of `MATE_SCORE` are mate scores. The TT stores
/// them relative to the position (see `tt::score_to_tt`) instead of relative to
/// the root, so a transposition reached at a different ply keeps the same
/// value.
pub const MATE_PLY_WINDOW: i32 = 1_000;

// ── Shallow-eval pruning margins ────────────────────────────────
// Each returns Some(margin) only at the depths where the technique applies.

/// Razoring: `static_eval + margin <= alpha` → prune low.
#[must_use]
pub fn razoring_margin(d: u32) -> Option<i32> {
    match d {
        0 => Some(400),
        1 => Some(600),
        2 => Some(900),
        _ => None,
    }
}

/// Reverse futility (both directions at this node):
/// `static_eval - margin >= beta` → prune high; `static_eval + margin <= alpha` → prune low.
#[must_use]
pub fn rfp_margin(d: u32) -> Option<i32> {
    if d <= 3 {
        Some(150 + 250 * d as i32)
    } else {
        None
    }
}

/// Futility: `static_eval + margin <= alpha` → skip shallow quiet nodes.
#[must_use]
pub fn futility_margin(d: u32) -> Option<i32> {
    match d {
        0 => Some(80),
        1 => Some(160),
        2 => Some(240),
        _ => None,
    }
}

/// Static-eval prune: `static_eval + margin <= alpha` → skip node.
#[must_use]
pub fn static_eval_prune_margin(d: u32) -> Option<i32> {
    if d >= 4 {
        Some(500 + 300 * d as i32)
    } else {
        None
    }
}

/// `ProbCut` (Kotani, Computer Shogi) fail-low margin, usable from depth ≥ 2:
/// `static_eval + margin <= alpha` → prune without generating moves. The
/// deeper-static-eval margin is larger, so shallower nodes take the smaller
/// `ProbCut` margin and keep more lookahead for a cheaper horizon.
#[must_use]
pub fn probcut_margin(d: u32) -> Option<i32> {
    if d >= 2 {
        Some(150 + 50 * (d as i32))
    } else {
        None
    }
}

// ── Null-move pruning ───────────────────────────────────────────
pub const NMP_MIN_DEPTH: u32 = 3;
pub const NMP_NO_PROGRESS_LIMIT: u32 = 100;
pub const NMP_MIN_SIDE_PIECES: usize = 4; // piece_count > 3
#[inline]
#[must_use]
pub fn nmp_reduction(d: u32) -> u32 {
    if d >= 6 { 3 } else { 2 }
}

// ── Capture beam (scaled by real branching) ─────────────────────
#[must_use]
pub fn capture_beam_base(d: u32) -> u32 {
    if d <= 2 {
        24
    } else if d <= 4 {
        12
    } else {
        6
    }
}
pub const CAPTURE_BEAM_MAX: usize = 96;
pub const BEAM_BRANCH_SCALE: usize = 128;

// ── Late Move Pruning (quiets) ──────────────────────────────────
pub const LMP_BRANCH_SCALE: usize = 128;
pub const LMP_MAX: usize = 64;
#[inline]
#[must_use]
pub fn lmp_base(d: u32, improving: bool) -> usize {
    (((3 + d * d) as i32).max(3) as usize) / if improving { 1 } else { 2 }
}

// ── Futility at move level ──────────────────────────────────────
pub const QUIET_FUTILITY_MAX_DEPTH: u32 = 2;
#[inline]
#[must_use]
pub fn quiet_futility_margin(d: u32) -> i32 {
    120 * d as i32 + 60
}
pub const CAPTURE_FUTILITY_MARGIN: i32 = 140;

// ── Late Move Reductions ────────────────────────────────────────
pub const LMR_MIN_MOVE_INDEX: usize = 3; // cur_move >= 3
pub const LMR_MIN_DEPTH: u32 = 3;
pub const TT_MOVE_EXT_MIN_DEPTH: u32 = 6;
#[inline]
#[must_use]
pub fn lmr_base(cur_move: usize) -> u32 {
    (cur_move as u32 / 3).min(3)
}
#[inline]
#[must_use]
pub fn lmr_depth_factor(d: u32) -> u32 {
    (d / 3).min(2)
}
/// A quiet with a strong history is statistically good — soften its reduction.
#[inline]
#[must_use]
pub fn lmr_history_soften(history: i32) -> u32 {
    (history / 8_000).min(2) as u32
}

// ── Quiescence ──────────────────────────────────────────────────
pub const MAX_QDEPTH: u32 = 6;
/// Below this piece count, leaves drop into quiescence; above it, the O(1)
/// static eval is used (a full QS at 800 pieces is prohibitive).
pub const QS_LEAF_PIECE_LIMIT: usize = 200;

// ── Eval tuning ────────────────────────────────────────────────
// Tunables of the hand-crafted evaluator (see `crate::eval`); tuning sessions
// and A/B experiments should only ever touch this file.

/// King safety: friendly pieces in the king's radius-3 box, weighted.
pub const KING_SAFETY_DEFENDER_WEIGHT: i32 = 5;
/// King mobility: weight of the free squares in the king's radius-2 box.
pub const KING_MOBILITY_WEIGHT: i32 = 2;
/// Material↔family eval interpolation as a percentage (50 = even blend).
pub const FAMILY_INTERP_WEIGHT: i32 = 50;
/// Royal center-exposure penalty: scale factor per doubled square of
/// Manhattan distance from the board centre. Royals are safer away from the
/// centre, so being close to it costs eval.
pub const ROYAL_CENTER_PENALTY: i32 = 2;

// ── Internal Iterative Deepening ────────────────────────────────
pub const IID_MIN_DEPTH: u32 = 4;

// ── Root aspiration windows ─────────────────────────────────────
#[inline]
#[must_use]
pub fn aspiration_window(depth: u32) -> i32 {
    if depth <= 4 { 64 } else { 200 }
}
/// Window growth factor after the first aspiration failure (×8).
pub const ASPIRATION_WINDOW_GROW: i32 = 8;
/// After this many failed re-searches, keep the bounded result.
pub const ASPIRATION_MAX_FAILS: u32 = 2;
/// Root-node first-move window refinement offset around the best score.
pub const ROOT_WINDOW_REFINE: i32 = 50;
/// Root aspiration is only refined once the best score beats alpha clearly.
pub const ROOT_WINDOW_REFINE_GATE: i32 = 100;

// ── Transposition table ─────────────────────────────────────────
// The table size is a RUNTIME setting ([`super::set_hash_mb`]); these are the
// default and the sanity bounds used when resizing. The historical
// `TT_SIZE = 1 << 22` buckets × 4 entries × 16 B = 256 MiB is the default,
// expressed here in MiB.
pub const TT_DEFAULT_MB: usize = 256;
pub const TT_MIN_MB: usize = 1;
pub const TT_MAX_MB: usize = 4 * 1024;

/// Memory ceiling used on 32-bit and Android builds.
pub const RESTRICTED_TT_MAX_MB: usize = 128;

fn available_memory_mb() -> Option<usize> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let key = text
            .lines()
            .find(|line| line.starts_with("MemAvailable:") || line.starts_with("MemFree:"))?;
        let kib = key.split_whitespace().nth(1)?.parse::<usize>().ok()?;
        Some(kib / 1024)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

/// Adaptive TT default that protects low-memory PCs and mobile devices.
#[must_use]
pub fn tt_default_mb() -> usize {
    let environment = std::env::var("TAIKYOKU_HASH_MB")
        .ok()
        .and_then(|value| value.parse::<usize>().ok());

    let mut default = if cfg!(target_pointer_width = "32") {
        32
    } else if cfg!(target_os = "android") {
        64
    } else {
        256
    };

    if let Some(available) = available_memory_mb() {
        let memory_budget = (available / 8).clamp(16, 256);
        default = default.min(memory_budget);
    }

    let max = tt_max_mb();
    environment.unwrap_or(default).clamp(TT_MIN_MB, max)
}

/// Highest TT size accepted on the current platform.
#[must_use]
pub fn tt_max_mb() -> usize {
    if cfg!(target_pointer_width = "32") || cfg!(target_os = "android") {
        RESTRICTED_TT_MAX_MB
    } else {
        TT_MAX_MB
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_tt_default_stays_within_platform_ceiling() {
        let default = tt_default_mb();
        assert!(default >= TT_MIN_MB);
        assert!(default <= tt_max_mb());
    }

    #[test]
    fn restricted_platform_has_safe_tt_ceiling() {
        if cfg!(target_pointer_width = "32") || cfg!(target_os = "android") {
            assert!(tt_max_mb() <= RESTRICTED_TT_MAX_MB);
        }
    }
}
pub const TT_BUCKET_WIDTH: usize = 4;

// ── Lazy SMP ────────────────────────────────────────────────────
/// Worker count when the caller asks for nothing specific: 1 keeps the plain
/// single-threaded search (and stays deterministic).
pub const DEFAULT_THREADS: usize = 1;
/// Hard cap on worker threads, so a typo cannot spawn thousands of OS threads.
pub const MAX_THREADS: usize = 64;

// ── History heuristics ──────────────────────────────────────────
pub const HIST_BONUS_CAP: i32 = 400; // (depth*depth).min(400)
pub const HIST_MAX: i32 = 32_767;
/// Killer slots are stored per ply; depth is clamped below this.
pub const KILLER_MAX_PLY: u32 = 127;
/// Quiets recorded per node for history-malus on beta cutoff.
pub const QUIETS_TRACKED_MAX: usize = 64;

// ==================================================================
// SearchConfig — technique on/off switches for testing & A/B experiments
// ==================================================================
//
// Every pruning/reduction/ordering technique can be toggled independently so
// that the search can be run with arbitrary subsets enabled. The default
// config has everything on (production behavior). A "minimal" config with
// everything off gives a plain alpha-beta for cross-validation tests.
//
// Example:
//     let mut cfg = SearchConfig::minimal();
//     cfg.tt = true;          // only TT on, everything else off
//     let s = Searcher::with_config(cfg);
/// Per-technique on/off switches. The flags are deliberately independent:
/// `research::ablate` flips each one at runtime to measure its contribution,
/// and the CLI exposes each as a toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchConfig {
    /// Hard node budget (0 = unlimited). `go nodes` and the difficulty
    /// presets set this; the search aborts as soon as the counter reaches it.
    pub node_limit: u64,
    flags: u16,
}

impl SearchConfig {
    const RAZORING: u16 = 1 << 0;
    const REVERSE_FUTILITY: u16 = 1 << 1;
    const FUTILITY: u16 = 1 << 2;
    const NULL_MOVE_PRUNING: u16 = 1 << 3;
    const STATIC_EVAL_PRUNE: u16 = 1 << 4;
    const TRANSPOSITION_TABLE: u16 = 1 << 5;
    const KILLER_MOVES: u16 = 1 << 6;
    const HISTORY_HEURISTIC: u16 = 1 << 7;
    const COUNTER_MOVES: u16 = 1 << 8;
    const INTERNAL_ITERATIVE_DEEPENING: u16 = 1 << 9;
    const LATE_MOVE_REDUCTIONS: u16 = 1 << 10;
    const LATE_MOVE_PRUNING: u16 = 1 << 11;
    const CAPTURE_BEAM: u16 = 1 << 12;
    const HASH_MOVE_EXTENSION: u16 = 1 << 13;
    const QUIESCENCE: u16 = 1 << 14;

    const fn has(self, bit: u16) -> bool {
        (self.flags & bit) != 0
    }
    fn set(&mut self, bit: u16, v: bool) {
        if v {
            self.flags |= bit;
        } else {
            self.flags &= !bit;
        }
    }

    #[must_use]
    pub const fn razoring(self) -> bool {
        self.has(Self::RAZORING)
    }
    pub fn set_razoring(&mut self, v: bool) {
        self.set(Self::RAZORING, v);
    }
    #[must_use]
    pub const fn reverse_futility(self) -> bool {
        self.has(Self::REVERSE_FUTILITY)
    }
    pub fn set_reverse_futility(&mut self, v: bool) {
        self.set(Self::REVERSE_FUTILITY, v);
    }
    #[must_use]
    pub const fn futility(self) -> bool {
        self.has(Self::FUTILITY)
    }
    pub fn set_futility(&mut self, v: bool) {
        self.set(Self::FUTILITY, v);
    }
    #[must_use]
    pub const fn null_move_pruning(self) -> bool {
        self.has(Self::NULL_MOVE_PRUNING)
    }
    pub fn set_null_move_pruning(&mut self, v: bool) {
        self.set(Self::NULL_MOVE_PRUNING, v);
    }
    #[must_use]
    pub const fn static_eval_prune(self) -> bool {
        self.has(Self::STATIC_EVAL_PRUNE)
    }
    pub fn set_static_eval_prune(&mut self, v: bool) {
        self.set(Self::STATIC_EVAL_PRUNE, v);
    }
    #[must_use]
    pub const fn transposition_table(self) -> bool {
        self.has(Self::TRANSPOSITION_TABLE)
    }
    pub fn set_transposition_table(&mut self, v: bool) {
        self.set(Self::TRANSPOSITION_TABLE, v);
    }
    #[must_use]
    pub const fn killer_moves(self) -> bool {
        self.has(Self::KILLER_MOVES)
    }
    pub fn set_killer_moves(&mut self, v: bool) {
        self.set(Self::KILLER_MOVES, v);
    }
    #[must_use]
    pub const fn history_heuristic(self) -> bool {
        self.has(Self::HISTORY_HEURISTIC)
    }
    pub fn set_history_heuristic(&mut self, v: bool) {
        self.set(Self::HISTORY_HEURISTIC, v);
    }
    #[must_use]
    pub const fn counter_moves(self) -> bool {
        self.has(Self::COUNTER_MOVES)
    }
    pub fn set_counter_moves(&mut self, v: bool) {
        self.set(Self::COUNTER_MOVES, v);
    }
    #[must_use]
    pub const fn internal_iterative_deepening(self) -> bool {
        self.has(Self::INTERNAL_ITERATIVE_DEEPENING)
    }
    pub fn set_internal_iterative_deepening(&mut self, v: bool) {
        self.set(Self::INTERNAL_ITERATIVE_DEEPENING, v);
    }
    #[must_use]
    pub const fn late_move_reductions(self) -> bool {
        self.has(Self::LATE_MOVE_REDUCTIONS)
    }
    pub fn set_late_move_reductions(&mut self, v: bool) {
        self.set(Self::LATE_MOVE_REDUCTIONS, v);
    }
    #[must_use]
    pub const fn late_move_pruning(self) -> bool {
        self.has(Self::LATE_MOVE_PRUNING)
    }
    pub fn set_late_move_pruning(&mut self, v: bool) {
        self.set(Self::LATE_MOVE_PRUNING, v);
    }
    #[must_use]
    pub const fn capture_beam(self) -> bool {
        self.has(Self::CAPTURE_BEAM)
    }
    pub fn set_capture_beam(&mut self, v: bool) {
        self.set(Self::CAPTURE_BEAM, v);
    }
    #[must_use]
    pub const fn hash_move_extension(self) -> bool {
        self.has(Self::HASH_MOVE_EXTENSION)
    }
    pub fn set_hash_move_extension(&mut self, v: bool) {
        self.set(Self::HASH_MOVE_EXTENSION, v);
    }
    #[must_use]
    pub const fn quiescence(self) -> bool {
        self.has(Self::QUIESCENCE)
    }
    pub fn set_quiescence(&mut self, v: bool) {
        self.set(Self::QUIESCENCE, v);
    }

    /// Everything on: the production default.
    #[must_use]
    pub fn production() -> Self {
        Self {
            node_limit: 0,
            flags: u16::MAX,
        }
    }

    /// Everything off: plain alpha-beta with move ordering still active
    /// (ordering itself is not a "technique" that changes correctness).
    #[must_use]
    pub fn minimal() -> Self {
        let mut s = Self {
            node_limit: 0,
            flags: 0,
        };
        s.set_transposition_table(true); // TT is read-only for move selection; keep on
        s
    }

    /// Only TT + killers + history (classic "engine" config without pruning).
    #[must_use]
    pub fn classic() -> Self {
        let mut s = SearchConfig::minimal();
        s.set_killer_moves(true);
        s.set_history_heuristic(true);
        s.set_counter_moves(true);
        s.set_internal_iterative_deepening(true);
        s.set_late_move_reductions(true);
        s.set_late_move_pruning(true);
        s.set_capture_beam(true);
        s.set_hash_move_extension(true);
        s.set_quiescence(true);
        s
    }
}

impl Default for SearchConfig {
    fn default() -> Self {
        SearchConfig::production()
    }
}

/// Node budget for a difficulty preset (`level` 20 = full strength).
///
/// The curve is geometric: level 0 is a few hundred nodes (barely a move),
/// each pair of levels roughly doubles the budget, and level 19 is ~100k
/// nodes — still far below what this engine searches in a second, which is
/// what a human opponent needs. Depth is capped separately by
/// [`skill_depth_limit`] so a large node budget cannot silently deepen a
/// low level.
#[must_use]
pub fn skill_node_limit(level: u32) -> u64 {
    if level >= 20 {
        0
    } else {
        200u64 << (level / 2)
    }
}

/// Depth cap paired with [`skill_node_limit`] (level 20+ keeps the normal
/// `DepthLimit`/time behaviour).
#[must_use]
pub fn skill_depth_limit(level: u32) -> u32 {
    if level >= 20 {
        32
    } else {
        (level / 4 + 1).min(32)
    }
}
