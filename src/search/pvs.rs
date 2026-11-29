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

//! PVS (Principal Variation Search) core.
//!
//! Structure of a node, in strict evaluation order:
//!   1. clock + terminal checks
//!   2. TT probe
//!   3. leaf handling (quiescence / static eval)
//!   4. shallow-eval pruning: razoring → RFP → futility
//!   5. null-move pruning
//!   6. Static-eval pruning
//!   7. internal iterative deepening
//!   8. staged movegen: capture beam (branching-scaled) → quiet LMP stage
//!   9. TT store
//!
//! NOTE: this variant has NO check and NO checkmate (SPEC §7.3): a move may
//! expose royals freely, and the game only ends when a side captures the
//! opponent's LAST royal (SPEC §7.2). There is no legality filtering by
//! king safety, no check extension, and no check-gated pruning. The
//! `in_check` bindings stay in the code (always false) so the gates read
//! naturally and can be wired up if a check rule is ever added.

use super::buffers::{PlyBuffers, SearchPool};
use super::heuristics::Heuristics;
use super::ordering;
use super::params::{self, SearchConfig};
use super::qsearch;
use super::tt::{self, Tt};
use crate::board::Board;
use crate::eval::{MATE_SCORE, evaluate};
use crate::types::{BLACK, GameResult, Move, WHITE, cell_piece};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// A (from, to) move pair tracked in quiet-move lists.
type MovePair = (u16, u16);

/// Per-node search state threaded through the recursive calls, replacing the
/// previous 8-argument `pvs(...)` signature.
///
/// Everything the search needs to reach lives here: the board cursor, the node
/// counter, the deadline, the cooperative stop flag, the per-ply scratch pool,
/// the transposition table and the heuristic tables. Nothing in this struct is
/// process-global, so two searches running at the same time are independent by
/// construction (see [`super::Searcher`]).
pub(crate) struct Ctx<'a> {
    /// Technique on/off switches (see [`super::params::SearchConfig`]).
    pub cfg: SearchConfig,
    pub board: &'a mut Board,
    pub nodes: &'a mut u64,
    pub deadline: Option<Instant>,
    pub ply: u32,
    /// Packed key of the move played at the parent node (for counter moves).
    pub prev_move: u32,
    /// Cooperative stop flag shared by every worker of this search. The
    /// master sets it once its own iterative deepening is done; helpers (which
    /// may have no wall-clock deadline at all, e.g. fixed-depth runs) then
    /// unwind promptly instead of searching to completion.
    pub stop: &'a AtomicBool,
    /// Per-ply scratch buffers: move lists and scoring arrays are recycled
    /// instead of malloc'ed per node.
    pub pool: &'a mut SearchPool,
    /// Transposition table of the searcher that started this search. Lazy SMP
    /// workers hold a clone of the same `Arc` — that sharing is deliberate.
    pub tt: &'a Tt,
    /// Killer / history / counter tables. Owned by the searcher (one per
    /// worker under Lazy SMP), so peers never fight over ordering counters.
    pub heur: &'a mut Heuristics,
}

impl Ctx<'_> {
    #[inline]
    pub(crate) fn past_deadline(&self) -> bool {
        if self.stop.load(Ordering::Relaxed) {
            return true;
        }
        self.deadline.is_some_and(|dl| Instant::now() >= dl)
    }

    /// Returns the score of a terminal position, or None if the game is on.
    fn terminal_score(&self, ply: u32) -> Option<i32> {
        let result = self.board.game_result()?;
        let stm = self.board.side_to_move;
        Some(match result {
            GameResult::BlackWins => {
                if stm == BLACK {
                    MATE_SCORE - ply as i32
                } else {
                    -(MATE_SCORE - ply as i32)
                }
            }
            GameResult::WhiteWins => {
                if stm == WHITE {
                    MATE_SCORE - ply as i32
                } else {
                    -(MATE_SCORE - ply as i32)
                }
            }
            GameResult::Draw => 0,
        })
    }

    /// Shallow-eval pruning that needs no move generation, in the original
    /// evaluation order: razoring → RFP (both directions) → futility.
    /// Returns Some(score) if the node can be pruned outright.
    #[allow(clippy::too_many_arguments)]
    // Hot movegen / search path: a parameters struct would add indirection without
    // improving readability, so the flat signature is kept on purpose.
    fn shallow_eval_prune(
        &mut self,
        d: u32,
        static_eval: i32,
        alpha: i32,
        beta: i32,
        in_check: bool,
    ) -> Option<i32> {
        // ── RAZORING (depth ≤ 2) ─────────────────────────────────
        if self.cfg.razoring {
            if let Some(margin) = params::razoring_margin(d) {
                if !in_check && params::mate_gate_ok(alpha) && static_eval + margin <= alpha {
                    return Some(alpha);
                }
            }
        }
        // ── REVERSE FUTILITY PRUNING (depth ≤ 3) ─────────────────
        if self.cfg.reverse_futility {
            if let Some(margin) = params::rfp_margin(d) {
                if !in_check && params::mate_gate_ok(alpha) {
                    if static_eval - margin >= beta {
                        return Some(beta);
                    }
                    if static_eval + margin <= alpha {
                        return Some(alpha);
                    }
                }
            }
        }
        // ── FUTILITY PRUNING (depth ≤ 2) ─────────────────────────
        if self.cfg.futility {
            if let Some(margin) = params::futility_margin(d) {
                if !in_check && params::mate_gate_ok(alpha) && static_eval + margin <= alpha {
                    return Some(alpha);
                }
            }
        }
        None
    }

    /// Null Move Pruning (depth ≥ 3): give the opponent a free move; if even
    /// then we're still ≥ beta, prune.
    fn null_move_prune(&mut self, d: u32, beta: i32, in_check: bool) -> Option<i32> {
        if !self.cfg.null_move_pruning || d < params::NMP_MIN_DEPTH || in_check {
            return None;
        }
        let side = self.board.side_to_move as usize;
        if self.board.no_progress_plies >= params::NMP_NO_PROGRESS_LIMIT
            || self.board.piece_list_len[side] < params::NMP_MIN_SIDE_PIECES
        {
            return None;
        }
        let r = params::nmp_reduction(d);
        self.board.null_move();
        let null_score = -self.pvs(d.saturating_sub(r), -beta, -(beta - 1));
        self.board.undo_null_move();
        if null_score >= beta { Some(beta) } else { None }
    }

    /// Static-eval prune (depth ≥ 4): if the static eval is far enough below
    /// alpha, skip searching this node because no move can realistically raise
    /// it above alpha. This is a static-evaluation cut, *not* the statistical
    /// `ProbCut` technique (Kotani, Computer Shogi) which uses a reduced search.
    fn static_eval_prune(
        &mut self,
        d: u32,
        static_eval: i32,
        alpha: i32,
        in_check: bool,
    ) -> Option<i32> {
        if !self.cfg.static_eval_prune {
            return None;
        }
        if let Some(margin) = params::static_eval_prune_margin(d) {
            if !in_check && params::mate_gate_ok(alpha) && static_eval + margin <= alpha {
                return Some(alpha);
            }
        }
        None
    }

    /// Internal Iterative Deepening: with no TT move at a non-trivial depth,
    /// run a shallow scout to obtain one from the TT.
    #[allow(clippy::too_many_arguments)]
    // Hot movegen / search path: a parameters struct would add indirection without
    // improving readability, so the flat signature is kept on purpose.
    fn iid_move(&mut self, d: u32, hash: u64, tt_move: u32, alpha: i32, beta: i32) -> u32 {
        if !self.cfg.internal_iterative_deepening || tt_move != 0 || d < params::IID_MIN_DEPTH {
            return tt_move;
        }
        let iid_d = d / 2 - 1;
        let _ = self.pvs(iid_d, -beta, -alpha);
        self.tt.probe(hash).map_or(0, |e| e.best_move)
    }

    /// Entry point kept free of state plumbing (see `Ctx`).
    pub fn run(&mut self, depth: u32, alpha: i32, beta: i32) -> i32 {
        // Every caller (full window, null-window probe, aspiration) maintains
        // beta > alpha; the flag logic in the TT store relies on this invariant.
        debug_assert!(beta > alpha, "pvs requires beta > alpha");
        *self.nodes += 1;

        // Time check: a node on this 1296-square board costs ~150-200us, so the
        // deadline is polled every 64 nodes (~10-15ms of real time). The bitwise
        // AND keeps the check itself essentially free.
        if *self.nodes & params::NODES_PER_CLOCK_CHECK == 0 && self.past_deadline() {
            return alpha;
        }

        // Terminal check
        if let Some(score) = self.terminal_score(self.ply) {
            return score;
        }

        // ── TT PROBE ──────────────────────────────────────────────
        let hash = self.board.tt_key();
        let tt_move = if self.cfg.transposition_table {
            self.tt.probe(hash).map_or(0, |e| e.best_move)
        } else {
            0
        };

        // Taikyoku has NO check (SPEC §7.3) — see module docs.
        let in_check = false;
        let d = depth; // effective depth (no extension)

        // ── QUIESCENCE AT LEAVES ──────────────────────────────────
        // At d == 0, run quiescence (capture-only) to avoid the horizon effect.
        // For d > 0, we genuinely generate and search moves — no leaf fast-path
        // shortcut that would fake depth. The fast capture generator + small
        // beams keep each node cheap enough to reach depth 6+.
        if d == 0 {
            let total = self.board.piece_list_len[0] + self.board.piece_list_len[1];
            if self.cfg.quiescence && total < params::QS_LEAF_PIECE_LIMIT {
                return qsearch::run(self, alpha, beta);
            }
            return evaluate(self.board);
        }

        // ── STATIC EVAL ───────────────────────────────────────────
        // With the incremental PSQT score, evaluate() is O(1) (just a couple
        // of table lookups + the king-safety term). Use it at every node —
        // no need for the cheaper-but-cruder material-only approximation.
        let static_eval = evaluate(self.board);

        // ── SHALLOW-EVAL PRUNING (razoring / RFP / futility) ──────
        if let Some(score) = self.shallow_eval_prune(d, static_eval, alpha, beta, in_check) {
            return score;
        }

        // ── NULL MOVE PRUNING ─────────────────────────────────────
        if let Some(score) = self.null_move_prune(d, beta, in_check) {
            return score;
        }

        // ── STATIC-EVAL PRUNE ─────────────────────────────────────
        if let Some(score) = self.static_eval_prune(d, static_eval, alpha, in_check) {
            return score;
        }

        // ── INTERNAL ITERATIVE DEEPENING ──────────────────────────
        // If no TT move, do a shallow search to get one.
        let iid_move = self.iid_move(d, hash, tt_move, alpha, beta);

        // ── SCRATCH BUFFER FOR THIS NODE ──────────────────────────
        // Taken for our own ply and handed back before returning, so the move
        // lists and scoring arrays are recycled instead of allocated. The
        // buffer is an owned value, which is why the recursive calls below can
        // borrow `&mut self` freely.
        let ply = self.ply as usize;
        let pb = self.pool.take(ply);
        let (score, pb) = self.search_node(pb, d, alpha, beta, static_eval, in_check, iid_move);
        self.pool.put(ply, pb);
        score
    }

    /// Recursive PVS call used inside the node logic.
    #[inline]
    fn pvs(&mut self, depth: u32, alpha: i32, beta: i32) -> i32 {
        self.run(depth, alpha, beta)
    }

    /// The move-generation + move-loop part of a PVS node, shared by `run`.
    ///
    /// `pb` is this node's scratch buffer; it is returned to the caller so it
    /// can be put back into the pool even on the early-return paths.
    /// Shallow capture futility: prune a late, poor-ordered capture whose
    /// material gain cannot raise `alpha`.
    #[allow(clippy::too_many_arguments)]
    fn capture_futility(
        &self,
        d: u32,
        in_check: bool,
        cur_move: usize,
        order_score: i32,
        alpha: i32,
        static_eval: i32,
        m: &Move,
        values: &[i32; 512],
    ) -> bool {
        if !self.cfg.futility
            || d > 2
            || in_check
            || cur_move == 0
            || order_score >= params::TACTICAL_BASE_SCORE
            || !params::mate_gate_ok(alpha)
        {
            return false;
        }
        let from_pt = cell_piece(self.board.cells[m.from_sq as usize]);
        let gain = ordering::capture_qs_score(self.board, m, values) + values[from_pt as usize];
        static_eval + gain + params::CAPTURE_FUTILITY_MARGIN <= alpha
    }

    /// Generate, score and order the tactical moves; return the capture beam.
    // Flat inputs from the hot loop; a context struct would add indirection.
    #[allow(clippy::too_many_arguments)]
    fn prepare_captures(
        &self,
        pb: &mut PlyBuffers,
        stm: u8,
        d: u32,
        iid_move: u32,
        values: &'static [i32; 512],
    ) -> usize {
        crate::attack::generate_captures_bb_into(&mut pb.caps, self.board);
        // A fixed beam prunes a far larger FRACTION of moves at this branching
        // factor (median 944), so scale it with the actual list length.
        let beam = if self.cfg.capture_beam {
            let base = params::capture_beam_base(d) as usize;
            (base * (1 + pb.caps.len() / params::BEAM_BRANCH_SCALE)).min(params::CAPTURE_BEAM_MAX)
        } else {
            pb.caps.len()
        };
        pb.cap_scores.clear();
        for m in &pb.caps {
            let packed = ordering::m_pack(m);
            let hist = self
                .heur
                .history_score(m.from_sq as usize, m.to_sq as usize, stm);
            let cntr = self.heur.counter_score(self.prev_move, packed);
            pb.cap_scores.push(ordering::score_move(
                self.heur, m, iid_move, hist, cntr, d, values,
            ));
        }
        beam
    }

    // This is the PVS core. Its branching (futility, PVS re-search, killers,
    // history, beam breaks, TT store) is inherent to the algorithm: further
    // extraction would scatter one decision across many helpers and make the
    // hot path harder to audit. The three largest self-contained blocks
    // (capture setup, futility checks, iteration reporting) are already
    // helpers; what remains is one coherent search step.
    #[allow(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        clippy::cognitive_complexity
    )]
    fn search_node(
        &mut self,
        mut pb: PlyBuffers,
        d: u32,
        mut alpha: i32,
        beta: i32,
        static_eval: i32,
        in_check: bool,
        iid_move: u32,
    ) -> (i32, PlyBuffers) {
        // Side to move at THIS node, captured before any apply_move flips it:
        // history tables are per-side, and the beta-cutoff blocks below run
        // after board.undo_move() has already restored the parent's side.
        let stm = self.board.side_to_move;
        let values = ordering::piece_vals();

        // ── BEST MOVE AS SCALAR ───────────────────────────────────
        // Track the best move as its packed u32 instead of a cloned Move.
        // The Move struct is a plain POD now (range captures are recomputed in
        // apply_move from from/to, no heap payload), but the TT only needs the
        // packed key anyway — cloning a 16-byte struct per alpha raise is pure
        // waste.
        let mut best_packed: u32 = 0;
        let mut tt_flag: u8 = 2; // UPPERBOUND
        let init_alpha = alpha;
        let mut searched = false;
        // Quiets tried so far at this node (for history malus on beta cutoff).
        // Fixed stack array: at most the beam + 1 quiets are ever tried before
        // the beam break, so 64 slots always suffice — no heap allocation per
        // node. MaybeUninit avoids zero-initialising 128 bytes on every node.
        let mut quiet_tried: [MaybeUninit<MovePair>; params::QUIETS_TRACKED_MAX] =
            [MaybeUninit::uninit(); params::QUIETS_TRACKED_MAX];
        let mut quiet_tried_n = 0usize;

        // ── STAGED MOVE GENERATION ────────────────────────────────
        // Generate captures first (cheap, ~10-50 moves), search them. Only if
        // no beta cutoff is found do we generate the full quiet move list
        // (~700 moves). This avoids generating ~700 quiet moves at every node
        // when a capture already causes a cutoff — the dominant cost of deep
        // search. Reference: docx §3.2 Futility Pruning & §4.4 Quiescence.
        // Both lists live in this node's pooled buffer: filling them costs no
        // allocation.
        let rps_beam = self.prepare_captures(&mut pb, stm, d, iid_move, values);
        let mut move_idx = 0usize;
        // ── Stage 1: captures + promotions ────────────────────────────
        // Order capture indices by score once (O(n log n)) instead of
        // linear-scanning for the max on every iteration (O(beam * n)).
        pb.cap_order.clear();
        pb.cap_order.extend(0..pb.caps.len() as u32);
        pb.cap_order
            .sort_unstable_by(|&a, &b| pb.cap_scores[b as usize].cmp(&pb.cap_scores[a as usize]));
        let mut cap_order_pos = 0usize;
        loop {
            if cap_order_pos >= pb.cap_order.len() {
                break;
            }
            let idx = pb.cap_order[cap_order_pos] as usize;
            cap_order_pos += 1;
            let order_score = pb.cap_scores[idx];
            let packed = ordering::m_pack(&pb.caps[idx]);
            // 0-based index counting LEGAL captures searched so far. Illegal
            // pseudo-legal captures (verified below) never consume a beam slot:
            // move_idx previously advanced before the legality filter, so the
            // first illegal captures could exhaust rps_beam without a single
            // valid move being searched. The increment happens after the filter.
            let cur_move = move_idx;
            if cur_move >= rps_beam && !in_check && searched {
                break;
            }
            if cur_move > 0 && self.past_deadline() {
                break;
            }
            let m = &pb.caps[idx];
            if self.capture_futility(
                d,
                in_check,
                cur_move,
                order_score,
                alpha,
                static_eval,
                m,
                values,
            ) {
                continue;
            }
            self.board.apply_move(m);
            // Every pseudo-legal move is legal in Taikyoku (no check): consume a
            // beam slot now, before the search.
            move_idx += 1;
            searched = true;
            let new_d = d.saturating_sub(1);
            let score = if cur_move == 0 {
                -self.pvs(new_d, -beta, -alpha)
            } else {
                let nw = -self.pvs(new_d, -alpha - 1, -alpha);
                if nw > alpha && nw < beta {
                    -self.pvs(new_d, -beta, -alpha)
                } else {
                    nw
                }
            };
            self.board.undo_move();
            if score > alpha {
                alpha = score;
                tt_flag = 0;
                best_packed = packed;
            }
            if alpha >= beta {
                tt_flag = 1;
                if order_score < params::TACTICAL_BASE_SCORE {
                    self.heur.killer_store(d, packed);
                    self.heur
                        .history_store(m.from_sq as usize, m.to_sq as usize, d, stm);
                }
                if self.prev_move != 0 {
                    self.heur.counter_store(self.prev_move, packed);
                }
                // History gravity: penalize the quiets that failed to cause a
                // cutoff, so next time the cutting move (and similar ones) are
                // tried first. (Standard technique: Stockfish's history malus.)
                for tried in quiet_tried.iter().take(quiet_tried_n) {
                    let (hf, ht) = unsafe { tried.assume_init() };
                    self.heur.history_malus(hf as usize, ht as usize, d, stm);
                }
                break;
            }
        }
        // ── Stage 2: quiet moves (only if no beta cutoff from captures) ──
        // LMP scaled by the REAL branching factor of the node. With ~700 quiets
        // per node on a 36x36 board, a fixed chess-calibrated threshold prunes a
        // far larger FRACTION than intended (TaikyokuShogi-Stockfish measured
        // 84-98% of quiets with chess thresholds on branching ~1000). The fix
        // scales the threshold with the node's branching so the pruned fraction
        // is comparable to chess:
        //   lmp_n = (3 + d^2) / (improving ? 1 : 2) * (1 + quiets / 128)
        if alpha < beta {
            // Quiets only: captures were already searched in Stage 1
            // (generate_captures_bb_into). Regenerating them here wastes ~50%
            // of movegen work per node on a 36x36 board with ~700 legal moves.
            crate::movegen::generate_pseudo_legal_quiets_into(&mut pb.moves, self.board);
            if pb.moves.is_empty() {
                return (-(MATE_SCORE - self.ply as i32), pb);
            }
            pb.scored.clear();
            for (i, m) in pb.moves.iter().enumerate() {
                let packed = ordering::m_pack(m);
                let hist = self
                    .heur
                    .history_score(m.from_sq as usize, m.to_sq as usize, stm);
                let cntr = self.heur.counter_score(self.prev_move, packed);
                let s = ordering::score_move(self.heur, m, iid_move, hist, cntr, d, values);
                pb.scored.push((s, i as u32, packed));
            }
            let n_quiets = pb.scored.len();
            let improving = static_eval > alpha;
            let lmp_n = if self.cfg.late_move_pruning {
                let lmp_base = params::lmp_base(d, improving);
                (lmp_base * (1 + n_quiets / params::LMP_BRANCH_SCALE))
                    .min(n_quiets)
                    .min(params::LMP_MAX)
            } else {
                n_quiets
            };
            let select_n = lmp_n;
            if select_n > 1 && pb.scored.len() > select_n {
                pb.scored
                    .select_nth_unstable_by(select_n - 1, |a, b| b.0.cmp(&a.0));
            } else {
                pb.scored.sort_unstable_by_key(|e| std::cmp::Reverse(e.0));
            }

            for &(order_score, idx, packed) in &pb.scored {
                let idx = idx as usize;
                // cur_move = count of quiets searched so far; only moves that are
                // actually searched consume a slot (the increment is after any
                // pruning continue).
                let cur_move = move_idx;
                if cur_move >= lmp_n && !in_check && searched {
                    break;
                }
                if cur_move > 0 && self.past_deadline() {
                    break;
                }
                // ── QUIET FUTILITY PRUNING (depth ≤ 2) ────────────
                if self.cfg.futility
                    && d <= params::QUIET_FUTILITY_MAX_DEPTH
                    && !in_check
                    && cur_move > 0
                    && order_score < params::TACTICAL_BASE_SCORE
                    && params::mate_gate_ok(alpha)
                    && static_eval + params::quiet_futility_margin(d) <= alpha
                {
                    continue;
                }
                if cur_move > 0 && self.past_deadline() {
                    break;
                }
                let m = &pb.moves[idx];
                self.board.apply_move(m);
                // Every pseudo-legal move is legal in Taikyoku (no check): consume
                // a beam slot now, before the search.
                move_idx += 1;
                searched = true;
                if order_score < params::TACTICAL_BASE_SCORE && quiet_tried_n < quiet_tried.len() {
                    quiet_tried[quiet_tried_n] = MaybeUninit::new((m.from_sq, m.to_sq));
                    quiet_tried_n += 1;
                }
                // Hash-move extension: give the TT's best move one extra ply.
                // NOTE: not a true singular extension (which would re-search at
                // reduced depth with the TT move EXCLUDED to verify it is the
                // only good move) — just a depth bump for the hash move.
                let tt_move_ext = self.cfg.hash_move_extension
                    && d >= params::TT_MOVE_EXT_MIN_DEPTH
                    && !in_check
                    && iid_move != 0
                    && packed == iid_move
                    && order_score < params::TACTICAL_BASE_SCORE;
                let reduction = if self.cfg.late_move_reductions
                    && cur_move >= params::LMR_MIN_MOVE_INDEX
                    && d >= params::LMR_MIN_DEPTH
                    && order_score < params::TACTICAL_BASE_SCORE
                    && !in_check
                {
                    let base = params::lmr_base(cur_move);
                    let depth_factor = params::lmr_depth_factor(d);
                    // A quiet with a strong history is statistically good —
                    // soften its reduction so it is not searched too shallowly
                    // (LMR + history interaction, standard in modern engines).
                    let soften = params::lmr_history_soften(self.heur.history_score(
                        m.from_sq as usize,
                        m.to_sq as usize,
                        stm,
                    ));
                    (base + depth_factor).saturating_sub(soften)
                } else {
                    0
                };
                let mut new_d = d.saturating_sub(1 + reduction);
                if tt_move_ext {
                    new_d = new_d.saturating_add(1);
                }
                let score;
                if cur_move == 0 {
                    score = -self.pvs(new_d, -beta, -alpha);
                } else if reduction > 0 {
                    let nw = -self.pvs(new_d, -alpha - 1, -alpha);
                    if nw > alpha && nw < beta {
                        score = -self.pvs(d.saturating_sub(1), -beta, -alpha);
                    } else {
                        score = nw;
                    }
                } else {
                    let nw = -self.pvs(new_d, -alpha - 1, -alpha);
                    if nw > alpha && nw < beta {
                        score = -self.pvs(new_d, -beta, -alpha);
                    } else {
                        score = nw;
                    }
                }
                self.board.undo_move();
                if score > alpha {
                    alpha = score;
                    tt_flag = 0;
                    best_packed = packed;
                }
                if alpha >= beta {
                    tt_flag = 1;
                    if order_score < params::TACTICAL_BASE_SCORE {
                        self.heur.killer_store(d, packed);
                        self.heur
                            .history_store(m.from_sq as usize, m.to_sq as usize, d, stm);
                    }
                    if self.prev_move != 0 {
                        self.heur.counter_store(self.prev_move, packed);
                    }
                    break;
                }
            }
        }

        // ── TT STORE ──────────────────────────────────────────────
        // Store whenever real moves were searched — including all-moves-fail-low
        // nodes (valid UPPERBOUND entries). Skipping those used to waste TT
        // probes on positions the tree reaches repeatedly via transpositions.
        if searched {
            self.tt.store(
                self.board.tt_key(),
                tt::TTEntry {
                    score: alpha,
                    depth: d.min(120) as i8,
                    flag: if alpha <= init_alpha { 2 } else { tt_flag },
                    // Coherence: tt_pack overrides this field with the ACTIVE
                    // generation, so a hardcoded 0 had no packed effect — but an
                    // inspected struct must not lie. Set the real generation.
                    generation: self.tt.generation(),
                    best_move: best_packed,
                    in_check: false, // no such thing as check in Taikyoku
                },
            );
        }

        (alpha, pb)
    }
}

/// Entry point used by the root search, which owns the stop flag, the scratch
/// pool, the transposition table and the heuristic tables so all four survive
/// across moves and iterations.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pvs_with_pool(
    board: &mut Board,
    depth: u32,
    alpha: i32,
    beta: i32,
    nodes: &mut u64,
    deadline: Option<Instant>,
    ply: u32,
    prev_move: u32,
    stop: &AtomicBool,
    pool: &mut SearchPool,
    tt: &Tt,
    heur: &mut Heuristics,
    cfg: SearchConfig,
) -> i32 {
    let mut ctx = Ctx {
        cfg,
        board,
        nodes,
        deadline,
        ply,
        prev_move,
        stop,
        pool,
        tt,
        heur,
    };
    ctx.run(depth, alpha, beta)
}
