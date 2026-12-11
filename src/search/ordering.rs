//! Move scoring and packing for move ordering.
//!
//! Priority ladder: 1) TT/hash move, 2) root hint, 3) tactical MVV-LVA,
//! 4) killers, 5) counter moves, 6) butterfly history.

use super::heuristics::Heuristics;
use super::params::{self, SearchConfig};
use crate::board::Board;
use crate::pieces;
use crate::types::{Move, cell_piece};
use std::sync::OnceLock;

/// Material values indexed by piece type (0 = empty), computed once.
pub(crate) fn piece_vals() -> &'static [i32; 512] {
    static V: OnceLock<[i32; 512]> = OnceLock::new();
    V.get_or_init(|| {
        let mut v = [0i32; 512];
        for pt in 1..=301u16 {
            v[pt as usize] = pieces::value(pt);
        }
        v
    })
}

/// Compact key for TT/killer/history tables: from | to<<11 | promo<<24.
#[inline]
pub(crate) fn m_pack(m: &Move) -> u32 {
    u32::from(m.from_sq) | (u32::from(m.to_sq) << 12) | (if m.promotion { 1 << 24 } else { 0 })
}

/// A capture/igui/mid-capture/range-capture/promotion — searched in stage 1.
#[inline]
pub(crate) fn is_tactical(m: &Move) -> bool {
    m.captured_piece != 0
        || m.mid_piece != 0
        || m.promotion
        || m.is_igui
        || (m.range_cap && m.caps_value != 0)
}

/// Context for move ordering. Bundles search config/heuristics so
/// `score_move` doesn't need a long argument list.
#[derive(Clone, Copy)]
pub(crate) struct MoveOrderCtx<'a> {
    pub cfg: SearchConfig,
    pub heur: &'a Heuristics,
    pub tt_move: u32,
    pub depth: u32,
    pub values: &'static [i32; 512],
}

/// Priority: 1) Hash move (TT)  2) MVV-LVA captures  3) Killers
/// 4) History  5) Counter
pub(crate) fn score_move(ctx: MoveOrderCtx<'_>, m: &Move, hist: i32, cntr: i32) -> i32 {
    let packed = m_pack(m);
    // 1) Hash move (from TT)
    if packed == ctx.tt_move {
        return params::TT_MOVE_SCORE;
    }
    // 2) Captures: MVV-LVA
    if is_tactical(m) {
        return tactical_score(ctx, m, hist);
    }
    quiet_score(ctx, packed, hist, cntr)
}

/// MVV-LVA score for a move already known to be tactical.
#[inline]
fn tactical_score(ctx: MoveOrderCtx<'_>, m: &Move, hist: i32) -> i32 {
    let mut score = params::TACTICAL_BASE_SCORE;
    let mut captures_royal = false;
    if m.captured_piece != 0 {
        captures_royal |= pieces::is_royal(m.captured_piece);
        score += ctx.values[m.captured_piece as usize] * 100;
    }
    if m.mid_piece != 0 {
        captures_royal |= pieces::is_royal(m.mid_piece);
        score += ctx.values[m.mid_piece as usize] * 100;
    }
    if m.range_cap && m.caps_value != 0 {
        score += m.caps_value * 100;
    }
    if m.promotion {
        score += params::PROMO_ORDER_BONUS;
    }
    // A capture of a royal is worth more than any material sweep: it can
    // decide the game (the last royal ends it) and must never fall outside
    // the capture beam. Range captures can never take a royal (RANK_ROYAL
    // is the highest rank), so `captured_piece`/`mid_piece` are enough.
    if captures_royal {
        score += params::ROYAL_CAPTURE_BONUS;
    }
    // Capture history: tactical moves accumulate butterfly-history weight
    // too, so repeated successful captures steer later ordering decisions.
    if ctx.cfg.history_heuristic() {
        score += hist;
    }
    score
}

/// Ordering score for the capture stage: every move in `pb.caps` is tactical
/// by construction (the generator only emits captures / igui / range sweeps
/// that captured something), so the classification test is skipped.
#[inline]
pub(crate) fn score_tactical(ctx: MoveOrderCtx<'_>, m: &Move, hist: i32) -> i32 {
    let packed = m_pack(m);
    if packed == ctx.tt_move {
        return params::TT_MOVE_SCORE;
    }
    tactical_score(ctx, m, hist)
}

/// Ordering score for the quiet stage. Quiet movegen drops every move with a
/// captured/mid piece or a range-capture value, and igui moves always carry a
/// captured piece, so a quiet-stage move is tactical exactly when it is a
/// quiet promotion.
#[inline]
pub(crate) fn score_quiet(ctx: MoveOrderCtx<'_>, m: &Move, hist: i32, cntr: i32) -> i32 {
    let packed = m_pack(m);
    if packed == ctx.tt_move {
        return params::TT_MOVE_SCORE;
    }
    if m.promotion {
        return tactical_score(ctx, m, hist);
    }
    quiet_score(ctx, packed, hist, cntr)
}

/// Killer / history / counter terms for a non-tactical move.
#[inline]
fn quiet_score(ctx: MoveOrderCtx<'_>, packed: u32, hist: i32, cntr: i32) -> i32 {
    // 3) Killer moves
    if ctx.cfg.killer_moves() {
        let kscore = ctx.heur.killer_score(ctx.depth, packed);
        if kscore > 0 {
            return kscore;
        }
    }
    // 4) History heuristic
    // 5) Counter move heuristic
    let history = if ctx.cfg.history_heuristic() { hist } else { 0 };
    let counter = if ctx.cfg.counter_moves() { cntr } else { 0 };
    history + counter
}

/// Cheap quiescence ordering score: total captured material (×10) minus the
/// moving piece's value, plus a promotion bonus. Used by QS and by capture
/// futility pruning in pvs.
pub(crate) fn capture_qs_score(board: &Board, m: &Move, values: &[i32; 512]) -> i32 {
    let from_pt = cell_piece(board.cells[m.from_sq as usize]);
    let mut score = 0;
    if m.captured_piece != 0 {
        score += values[m.captured_piece as usize] * 10;
    }
    if m.mid_piece != 0 {
        score += values[m.mid_piece as usize] * 10;
    }
    if m.range_cap {
        score += m.caps_value * 10;
    }
    if m.promotion {
        if let Some(promoted) = pieces::promotes_to(from_pt) {
            score += values[promoted as usize] - values[from_pt as usize];
        } else {
            score += 2500;
        }
    }
    score - values[from_pt as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::params::SearchConfig;
    use crate::types::Move;

    #[test]
    fn score_move_respects_heuristic_switches() {
        let mut heur = Heuristics::new();
        let m = Move::simple(0, 1);
        let packed = m_pack(&m);
        heur.killer_store(5, packed);
        let values = piece_vals();

        let mut cfg = SearchConfig::minimal();
        cfg.set_killer_moves(false);
        cfg.set_history_heuristic(false);
        cfg.set_counter_moves(false);
        let ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: 0,
            depth: 5,
            values,
        };
        assert_eq!(score_move(ctx, &m, 1000, 2000), 0);

        cfg.set_killer_moves(true);
        let ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: 0,
            depth: 5,
            values,
        };
        assert_eq!(score_move(ctx, &m, 1000, 2000), params::KILLER1_SCORE);

        cfg.set_killer_moves(false);
        cfg.set_history_heuristic(true);
        let ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: 0,
            depth: 5,
            values,
        };
        assert_eq!(score_move(ctx, &m, 1000, 2000), 1000);

        cfg.set_history_heuristic(false);
        cfg.set_counter_moves(true);
        let ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: 0,
            depth: 5,
            values,
        };
        assert_eq!(score_move(ctx, &m, 1000, 2000), 2000);
    }

    #[test]
    fn royal_captures_outrank_material_sweeps_and_tt_outranks_royals() {
        let values = piece_vals();
        let heur = Heuristics::new();
        let cfg = SearchConfig::minimal();
        let ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: 0,
            depth: 5,
            values,
        };

        // A range capture that sweeps a lot of material: `caps_value * 100`
        // dominates the old 2M TT/3M root bands on a 36x36 board.
        let mut sweep = Move::simple(0, 1);
        sweep.range_cap = true;
        sweep.caps_value = 3_000_000;
        sweep.captured_piece = 1;
        let sweep_score = score_move(ctx, &sweep, 0, 0);

        // A royal capture (CP = piece type 29, value 50000).
        let mut royal = Move::simple(2, 3);
        royal.captured_piece = 29;
        let royal_score = score_move(ctx, &royal, 0, 0);

        assert!(
            royal_score > sweep_score,
            "royal capture ({royal_score}) must outrank a material sweep ({sweep_score})"
        );
        assert!(
            params::ROOT_HINT_SCORE > royal_score,
            "root hint must stay above royal captures"
        );
        const { assert!(params::TT_MOVE_SCORE > params::ROOT_HINT_SCORE) };

        // The hash move is always first, even over a royal capture.
        let tt_ctx = MoveOrderCtx {
            cfg,
            heur: &heur,
            tt_move: m_pack(&royal),
            depth: 5,
            values,
        };
        let tt_score = score_move(tt_ctx, &royal, 0, 0);
        assert!(tt_score > royal_score);
    }
}
