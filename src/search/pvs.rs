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
use super::tt::{self, TtSnapshot};
use crate::board::Board;
use crate::eval::{MATE_SCORE, evaluate};
use crate::types::{BLACK, GameResult, Move, WHITE, cell_piece};
use std::mem::MaybeUninit;
use std::ops::ControlFlow;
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
    /// Current node ply, measured from the PVS search root. [`Ctx::pvs`]
    /// increments it for every child and restores it on return; IID searches
    /// the same node, so it calls [`Ctx::run`] directly.
    pub ply: u32,
    /// Whether a TT score may cut this node. IID temporarily disables it: the
    /// reduced same-position search exists to obtain a move, and a cutoff
    /// would answer it from the very entry that triggered the IID.
    pub tt_cutoff_ok: bool,
    /// Whether null-move pruning may run here. Cleared for the subtree after a
    /// null move, so two null moves cannot be played consecutively.
    pub null_move_ok: bool,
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
    /// Search-scoped, lock-free view of the searcher's transposition table.
    /// Lazy SMP workers each take their own snapshot of the same shared table,
    /// so a probe never acquires the table lock.
    pub tt: &'a TtSnapshot,
    /// Killer / history / counter tables. Owned by the searcher (one per
    /// worker under Lazy SMP), so peers never fight over ordering counters.
    pub heur: &'a mut Heuristics,
    /// Packed move excluded from this node's move lists. The true singular
    /// extension re-searches a node with the TT move under verification
    /// (`iid_move`) left out, so that move's authority can be challenged by
    /// the moves actually searched instead of being assumed from the entry.
    /// `0` means "no exclusion".
    pub skip_move: u32,
}

#[derive(Clone, Copy)]
struct RunInner {
    d: u32,
    alpha: i32,
    beta: i32,
    hash: u64,
    tt_move: u32,
    in_check: bool,
}
#[derive(Clone, Copy)]
struct NodeSearch {
    d: u32,
    alpha: i32,
    beta: i32,
    static_eval: i32,
    in_check: bool,
    iid_move: u32,
}
struct NodeSt {
    d: u32,
    alpha: i32,
    beta: i32,
    static_eval: i32,
    in_check: bool,
    iid_move: u32,
    stm: u8,
    best_packed: u32,
    tt_flag: u8,
    init_alpha: i32,
    searched: bool,
    move_idx: usize,
    quiet_idx: usize,
    quiet_tried_n: usize,
}
#[derive(Clone, Copy)]
struct EvalPrune {
    depth: u32,
    static_eval: i32,
    alpha: i32,
    beta: i32,
    in_check: bool,
}
#[derive(Clone, Copy)]
struct IidProbe {
    depth: u32,
    hash: u64,
    tt_move: u32,
    alpha: i32,
    beta: i32,
}
#[derive(Clone, Copy)]
struct CapPrep {
    stm: u8,
    depth: u32,
    iid_move: u32,
    values: &'static [i32; 512],
}
#[derive(Clone, Copy)]
struct CapFut<'a> {
    depth: u32,
    in_check: bool,
    cur_move: usize,
    order_score: i32,
    alpha: i32,
    static_eval: i32,
    m: &'a Move,
    values: &'a [i32; 512],
}

impl Ctx<'_> {
    /// True once the configured node budget is exhausted (0 = unlimited).
    #[inline]
    pub(crate) fn node_limit_reached(&self) -> bool {
        self.cfg.node_limit != 0 && *self.nodes >= self.cfg.node_limit
    }

    #[inline]
    pub(crate) fn past_deadline(&self) -> bool {
        if self.stop.load(Ordering::Relaxed) || self.node_limit_reached() {
            return true;
        }
        if self.deadline.is_some_and(|dl| Instant::now() >= dl) {
            // An expired wall-clock budget must be sticky. Otherwise every
            // remaining move loop keeps calling the recursive search (which
            // aborts only on its next 64-node clock sample), and a large
            // 36×36 move list can spend seconds of extra work after the
            // budget is gone. Publishing the stop flag makes `abort_requested`
            // unwind those loops immediately, exactly as an external `stop`
            // does. Fixed-depth searches have no deadline and are unaffected.
            self.stop.store(true, Ordering::Relaxed);
            return true;
        }
        false
    }

    /// Cheap abort test for per-move loops: the cooperative stop flag and the
    /// node budget, but **not** the wall clock.
    ///
    /// Reading the clock costs an `Instant::now()` per candidate move. The
    /// recursive node entry ([`Ctx::run`] / [`Ctx::qsearch`]) already samples it
    /// every `NODES_PER_CLOCK_CHECK` nodes, so a time-limited search unwinds
    /// within a bounded number of children without paying for that syscall in
    /// every loop iteration.
    #[inline]
    pub(crate) fn abort_requested(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.node_limit_reached()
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

    /// At a depth-1 leaf, give the side to move one extra "virtual ply" for an
    /// immediate royal capture.
    ///
    /// Taikyoku has no check, so the only way to lose is to let the opponent
    /// capture the last royal. A 1-ply search would otherwise never see that
    /// reply and happily hang a royal. This runs only on the root-child leaf
    /// (search ply 0), which is exactly the opponent's reply at depth 1; deeper
    /// leaves keep the full qsearch path and are not charged this movegen.
    fn royal_capture_leaf(&mut self) -> Option<i32> {
        if self.ply != 0 {
            return None;
        }
        let mut caps = Vec::new();
        crate::attack::generate_captures_bb_into(&mut caps, self.board);
        let mut best: Option<i32> = None;
        for m in &caps {
            if m.captured_piece == 0 || !crate::pieces::is_royal(m.captured_piece) {
                continue;
            }
            self.board.apply_move(m);
            // After the capture the opponent is to move, so `terminal_score`
            // is from their perspective: negate it back to ours.
            let score = self
                .terminal_score(self.ply + 1)
                .map_or_else(|| -evaluate(self.board), |s| -s);
            self.board.undo_move();
            if best.is_none_or(|b| score > b) {
                best = Some(score);
            }
        }
        best
    }

    fn shallow_eval_prune(&mut self, p: EvalPrune) -> Option<i32> {
        let (d, static_eval, alpha, beta, in_check) =
            (p.depth, p.static_eval, p.alpha, p.beta, p.in_check);
        // ── RAZORING (depth ≤ 2) ─────────────────────────────────
        if self.cfg.razoring()
            && let Some(margin) = params::razoring_margin(d)
            && !in_check
            && params::mate_gate_ok(alpha)
            && static_eval + margin <= alpha
        {
            return Some(alpha);
        }
        // ── REVERSE FUTILITY PRUNING (depth ≤ 3) ─────────────────
        if self.cfg.reverse_futility()
            && let Some(margin) = params::rfp_margin(d)
            && !in_check
            && params::mate_gate_ok(alpha)
        {
            if static_eval - margin >= beta {
                return Some(beta);
            }
            if static_eval + margin <= alpha {
                return Some(alpha);
            }
        }
        // ── FUTILITY PRUNING (depth ≤ 2) ─────────────────────────
        if self.cfg.futility()
            && let Some(margin) = params::futility_margin(d)
            && !in_check
            && params::mate_gate_ok(alpha)
            && static_eval + margin <= alpha
        {
            return Some(alpha);
        }
        None
    }

    /// Null Move Pruning (depth ≥ 3): give the opponent a free move; if even
    /// then we're still ≥ beta, prune.
    ///
    /// The static-eval gate is essential: below `beta` the reduced search can
    /// almost never fail high, so it would only burn nodes. `null_move_ok`
    /// rejects a second null move in a row.
    fn null_move_prune(
        &mut self,
        d: u32,
        beta: i32,
        static_eval: i32,
        in_check: bool,
    ) -> Option<i32> {
        if !self.cfg.null_move_pruning()
            || d < params::NMP_MIN_DEPTH
            || in_check
            || !self.null_move_ok
            || static_eval < beta
        {
            return None;
        }
        let side = self.board.side_to_move as usize;
        if self.board.no_progress_plies >= params::NMP_NO_PROGRESS_LIMIT
            || self.board.piece_list_len[side] < params::NMP_MIN_SIDE_PIECES
        {
            return None;
        }
        let r = params::nmp_reduction(d);
        let null_move_ok = self.null_move_ok;
        self.null_move_ok = false;
        self.board.null_move();
        // No move was played, so the child has no counter-move predecessor.
        let null_score = -self.pvs_child(d.saturating_sub(r), -beta, -(beta - 1), 0);
        self.board.undo_null_move();
        self.null_move_ok = null_move_ok;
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
        if !self.cfg.static_eval_prune() {
            return None;
        }
        // Real ProbCut: any fail-low horizon can be cut with a static-eval
        // margin. Deeper nodes use the static-eval margin, shallower ones the
        // cheaper ProbCut margin — so the technique runs from depth ≥ 2, not
        // only at the deep leaves.
        let margin = params::static_eval_prune_margin(d).or_else(|| params::probcut_margin(d));
        if let Some(margin) = margin
            && !in_check
            && params::mate_gate_ok(alpha)
            && static_eval + margin <= alpha
        {
            return Some(alpha);
        }
        None
    }

    fn iid_move(&mut self, p: IidProbe) -> u32 {
        let (d, hash, tt_move, alpha, beta) = (p.depth, p.hash, p.tt_move, p.alpha, p.beta);
        if !self.cfg.internal_iterative_deepening() || tt_move != 0 || d < params::IID_MIN_DEPTH {
            return tt_move;
        }
        let iid_d = d / 2 - 1;
        // Same position, not a child: use `run` so the ply (and the mate
        // distance / pool slot) does not move. Disable TT cutoffs for the
        // scout, otherwise the entry that caused the IID answers it and no
        // move is ever produced.
        let tt_cutoff_ok = self.tt_cutoff_ok;
        self.tt_cutoff_ok = false;
        // Same position, same window: the score is discarded, but searching
        // the real window makes the TT's best move reliable.
        let _ = self.run(iid_d, alpha, beta);
        self.tt_cutoff_ok = tt_cutoff_ok;
        self.tt.probe(hash).map_or(0, |e| e.best_move)
    }

    /// Entry point kept free of state plumbing (see `Ctx`).
    pub fn run(&mut self, depth: u32, alpha: i32, beta: i32) -> i32 {
        debug_assert!(beta > alpha, "pvs requires beta > alpha");
        *self.nodes += 1;
        if self.node_limit_reached() {
            return alpha;
        }
        if *self.nodes & params::NODES_PER_CLOCK_CHECK == 0 && self.past_deadline() {
            return alpha;
        }
        if let Some(score) = self.terminal_score(self.ply) {
            return score;
        }
        let hash = self.board.tt_key();
        let tt_entry = if self.cfg.transposition_table() {
            self.tt.probe(hash)
        } else {
            None
        };
        let tt_move = tt_entry.map_or(0, |e| e.best_move);
        let (in_check, d) = (false, depth);
        if let Some(entry) = tt_entry
            && self.tt_cutoff_ok
            && d > 0
            && beta - alpha == 1
            && entry.depth as u32 >= d
        {
            let score = tt::score_from_tt(entry.score, self.ply);
            match entry.flag {
                0 => return score,
                1 if score >= beta => return score,
                2 if score <= alpha => return score,
                _ => {}
            }
        }
        if d == 0 {
            let total = self.board.piece_list_len[0] + self.board.piece_list_len[1];
            if self.cfg.quiescence() && total < params::QS_LEAF_PIECE_LIMIT {
                return qsearch::run(self, alpha, beta);
            }
            if let Some(score) = self.royal_capture_leaf() {
                return score;
            }
            return evaluate(self.board);
        }
        self.run_inner(RunInner {
            d,
            alpha,
            beta,
            hash,
            tt_move,
            in_check,
        })
    }

    fn run_inner(&mut self, p: RunInner) -> i32 {
        let (d, alpha, beta, hash, tt_move, in_check) =
            (p.d, p.alpha, p.beta, p.hash, p.tt_move, p.in_check);
        let static_eval = evaluate(self.board);
        if let Some(score) = self.shallow_eval_prune(EvalPrune {
            depth: d,
            static_eval,
            alpha,
            beta,
            in_check,
        }) {
            return score;
        }
        if let Some(score) = self.null_move_prune(d, beta, static_eval, in_check) {
            return score;
        }
        if let Some(score) = self.static_eval_prune(d, static_eval, alpha, in_check) {
            return score;
        }
        let iid_move = self.iid_move(IidProbe {
            depth: d,
            hash,
            tt_move,
            alpha,
            beta,
        });
        let ply = self.ply as usize;
        let pb = self.pool.take(ply);
        let tt_move_ext = self.cfg.hash_move_extension()
            && d >= params::TT_MOVE_EXT_MIN_DEPTH
            && !in_check
            && iid_move != 0;
        let sing_depth = if tt_move_ext { d.saturating_sub(1) } else { d };
        let tt_cutoff_ok = self.tt_cutoff_ok;
        if tt_move_ext {
            self.skip_move = iid_move;
            self.tt_cutoff_ok = false;
        }
        let (score, pb) = self.search_node(
            pb,
            NodeSearch {
                d: sing_depth,
                alpha,
                beta,
                static_eval,
                in_check,
                iid_move,
            },
        );
        self.tt_cutoff_ok = tt_cutoff_ok;
        self.skip_move = 0;
        self.pool.put(ply, pb);
        score
    }

    /// Recursive PVS call used inside the node logic.
    ///
    /// This is the only place the ply advances. `run` is used directly for
    /// same-position searches (IID), which must not change the ply.
    #[inline]
    fn pvs(&mut self, depth: u32, alpha: i32, beta: i32) -> i32 {
        self.ply += 1;
        let score = self.run(depth, alpha, beta);
        self.ply -= 1;
        score
    }

    /// Search a child position after `packed`. `prev_move` is the parent move
    /// the counter-move table is keyed by, so it has to follow the tree
    /// instead of staying at the root's previous move.
    #[inline]
    fn pvs_child(&mut self, depth: u32, alpha: i32, beta: i32, packed: u32) -> i32 {
        let prev = self.prev_move;
        self.prev_move = packed;
        let score = self.pvs(depth, alpha, beta);
        self.prev_move = prev;
        score
    }

    /// The move-generation + move-loop part of a PVS node, shared by `run`.
    ///
    /// `pb` is this node's scratch buffer; it is returned to the caller so it
    /// can be put back into the pool even on the early-return paths.
    fn capture_futility(&self, p: CapFut<'_>) -> bool {
        let (d, in_check, cur_move, order_score, alpha, static_eval, m, values) = (
            p.depth,
            p.in_check,
            p.cur_move,
            p.order_score,
            p.alpha,
            p.static_eval,
            p.m,
            p.values,
        );
        if !self.cfg.futility()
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

    fn prepare_captures(&self, pb: &mut PlyBuffers, p: CapPrep) -> usize {
        let (stm, d, iid_move, values) = (p.stm, p.depth, p.iid_move, p.values);
        crate::attack::generate_captures_bb_into(&mut pb.caps, self.board);
        // A fixed beam prunes a far larger FRACTION of moves at this branching
        // factor (median 944), so scale it with the actual list length.
        let beam = if self.cfg.capture_beam() {
            let base = params::capture_beam_base(d) as usize;
            (base * (1 + pb.caps.len() / params::BEAM_BRANCH_SCALE)).min(params::CAPTURE_BEAM_MAX)
        } else {
            pb.caps.len()
        };
        pb.cap_scores.clear();
        let order_ctx = ordering::MoveOrderCtx {
            cfg: self.cfg,
            heur: self.heur,
            tt_move: iid_move,
            depth: d,
            values,
        };
        for m in &pb.caps {
            let hist = if self.cfg.history_heuristic() {
                self.heur
                    .history_score(m.from_sq as usize, m.to_sq as usize, stm)
            } else {
                0
            };
            // No counter-move term: every move in `pb.caps` is tactical and
            // `score_move` only adds the counter score on the quiet branch, so
            // computing it here was a wasted hash lookup per capture.
            pb.cap_scores
                .push(ordering::score_tactical(order_ctx, m, hist));
        }
        beam
    }

    // PVS core. Capture/quiet stages are split out so each step stays auditable.
    fn search_node(&mut self, mut pb: PlyBuffers, n: NodeSearch) -> (i32, PlyBuffers) {
        let (mut d, mut alpha, beta, static_eval, in_check, iid_move) =
            (n.d, n.alpha, n.beta, n.static_eval, n.in_check, n.iid_move);
        // Side to move at THIS node, captured before any apply_move flips it:
        // history tables are per-side, and the beta-cutoff blocks below run
        // after board.undo_move() has already restored the parent's side.
        let stm = self.board.side_to_move;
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
        let quiet_tried_n = 0usize;

        // ── STAGED MOVE GENERATION ────────────────────────────────
        // Generate captures first (cheap, ~10-50 moves), search them. Only if
        // no beta cutoff is found do we generate the full quiet move list
        // (~700 moves). This avoids generating ~700 quiet moves at every node
        // when a capture already causes a cutoff — the dominant cost of deep
        // search. Reference: docx §3.2 Futility Pruning & §4.4 Quiescence.
        // Both lists live in this node's pooled buffer: filling them costs no
        // allocation.
        let mut st = NodeSt {
            d,
            alpha,
            beta,
            static_eval,
            in_check,
            iid_move,
            stm,
            best_packed,
            tt_flag,
            init_alpha,
            searched,
            move_idx: 0,
            quiet_idx: 0,
            quiet_tried_n,
        };
        self.search_captures(&mut st, &mut pb, &quiet_tried);
        alpha = st.alpha;
        best_packed = st.best_packed;
        tt_flag = st.tt_flag;
        searched = st.searched;
        d = st.d;
        st.alpha = alpha;
        st.best_packed = best_packed;
        st.tt_flag = tt_flag;
        st.searched = searched;
        st.quiet_tried_n = quiet_tried_n;
        st.d = d;
        if let ControlFlow::Break(score) = self.search_quiets(&mut st, &mut pb, &mut quiet_tried) {
            return (score, pb);
        }
        let (alpha, mut best_packed, tt_flag, init_alpha, d) =
            (st.alpha, st.best_packed, st.tt_flag, st.init_alpha, st.d);
        // A failed-low singular re-search found no better move, so the excluded
        // (TT) move is still the best candidate: keep it as the stored best move.
        if self.skip_move != 0 && best_packed == 0 {
            best_packed = iid_move;
        }
        if searched && !self.past_deadline() {
            self.tt.store(
                self.board.tt_key(),
                tt::TTEntry {
                    score: tt::score_to_tt(alpha, self.ply),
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

    #[allow(clippy::too_many_lines, clippy::cognitive_complexity)]
    fn search_captures(
        &mut self,
        st: &mut NodeSt,
        pb: &mut PlyBuffers,
        quiet_tried: &[MaybeUninit<MovePair>; params::QUIETS_TRACKED_MAX],
    ) {
        let mut alpha = st.alpha;
        let mut best_packed = st.best_packed;
        let mut tt_flag = st.tt_flag;
        let mut searched = st.searched;
        let d = st.d;
        let beta = st.beta;
        let static_eval = st.static_eval;
        let in_check = st.in_check;
        let stm = st.stm;
        let iid_move = st.iid_move;
        let quiet_tried_n = st.quiet_tried_n;
        let values = ordering::piece_vals();
        let rps_beam = self.prepare_captures(
            pb,
            CapPrep {
                stm,
                depth: d,
                iid_move,
                values,
            },
        );
        // Captures and quiets need independent counters: LMP/LMR must see how
        // many QUIETS were searched, not captures + quiets.
        let mut move_idx = 0usize;
        let quiet_idx = 0usize;
        // ── Stage 1: captures + promotions ────────────────────────────
        // Order capture indices by score. Only the beam (plus one, so a
        // `skip_move` in the beam does not fall through into an unordered
        // tail) is ever searched, so partition the top K in O(n) and sort
        // just that prefix instead of sorting the whole list.
        pb.cap_keys.clear();
        pb.cap_keys.extend(
            pb.cap_scores
                .iter()
                .enumerate()
                .map(|(i, &s)| (((i64::from(s) - i64::from(i32::MIN)) as u64) << 32) | i as u64),
        );
        // In check the beam is disabled, so every capture can be searched and
        // the whole list must stay ordered. Outside check, `searched` is always
        // true once `cur_move` can pass the beam (the first capture is never
        // futility-pruned), so the unordered tail is unreachable.
        let keep = if in_check {
            pb.cap_keys.len()
        } else {
            rps_beam.saturating_add(1).min(pb.cap_keys.len())
        };
        // Descending by score = descending by the high 32 bits. The low half
        // (the index) is ignored, reproducing the old tie order exactly.
        if keep > 1 && pb.cap_keys.len() > keep {
            pb.cap_keys
                .select_nth_unstable_by(keep - 1, |a, b| (b >> 32).cmp(&(a >> 32)));
            let (head, _) = pb.cap_keys.split_at_mut(keep);
            head.sort_unstable_by_key(|a| std::cmp::Reverse(a >> 32));
        } else {
            pb.cap_keys
                .sort_unstable_by_key(|a| std::cmp::Reverse(a >> 32));
        }
        let mut cap_order_pos = 0usize;
        loop {
            if cap_order_pos >= pb.cap_keys.len() {
                break;
            }
            let idx = (pb.cap_keys[cap_order_pos] & 0xffff_ffff) as usize;
            cap_order_pos += 1;
            let order_score = pb.cap_scores[idx];
            let packed = ordering::m_pack(&pb.caps[idx]);
            // True singular extension: the move under TT verification
            // (`skip_move`) is excluded from this re-search.
            if self.skip_move != 0 && packed == self.skip_move {
                continue;
            }
            // 0-based index counting LEGAL captures searched so far. Illegal
            // pseudo-legal captures (verified below) never consume a beam slot:
            // move_idx previously advanced before the legality filter, so the
            // first illegal captures could exhaust rps_beam without a single
            // valid move being searched. The increment happens after the filter.
            let cur_move = move_idx;
            if cur_move >= rps_beam && !in_check && searched {
                break;
            }
            if cur_move > 0 && self.abort_requested() {
                break;
            }
            let m = &pb.caps[idx];
            if self.capture_futility(CapFut {
                depth: d,
                in_check,
                cur_move,
                order_score,
                alpha,
                static_eval,
                m,
                values,
            }) {
                continue;
            }
            self.board.apply_move(m);
            // Every pseudo-legal move is legal in Taikyoku (no check): consume a
            // beam slot now, before the search.
            move_idx += 1;
            searched = true;
            let new_d = d.saturating_sub(1);
            // Repetition avoidance: a move that returns to a position seen
            // before ends the game as a draw (three-fold repetition). Short-
            // circuit to the draw score instead of walking the repetition loop.
            let repetition_draw = self.board.repetition_reached();
            let score = if repetition_draw {
                0
            } else if cur_move == 0 {
                -self.pvs_child(new_d, -beta, -alpha, packed)
            } else {
                let nw = -self.pvs_child(new_d, -alpha - 1, -alpha, packed);
                if nw > alpha && nw < beta {
                    -self.pvs_child(new_d, -beta, -alpha, packed)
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
                if order_score < params::TACTICAL_BASE_SCORE && self.cfg.killer_moves() {
                    self.heur.killer_store(d, packed);
                }
                // Capture history / continuation history: a capture that causes
                // a beta cutoff is a continuation move on the tactical line, so
                // it feeds the butterfly history table just like a quiet cutoff.
                if self.cfg.history_heuristic() {
                    self.heur
                        .history_store(m.from_sq as usize, m.to_sq as usize, d, stm);
                }
                if self.cfg.counter_moves() && self.prev_move != 0 {
                    self.heur.counter_store(self.prev_move, packed);
                }
                // History gravity: penalize the quiets that failed to cause a
                // cutoff, so next time the cutting move (and similar ones) are
                // tried first. (Standard technique: Stockfish's history malus.)
                if self.cfg.history_heuristic() {
                    for tried in quiet_tried.iter().take(quiet_tried_n) {
                        let (hf, ht) = unsafe { tried.assume_init() };
                        self.heur.history_malus(hf as usize, ht as usize, d, stm);
                    }
                }
                break;
            }
        }
        st.alpha = alpha;
        st.best_packed = best_packed;
        st.tt_flag = tt_flag;
        st.searched = searched;
        st.move_idx = move_idx;
        st.quiet_idx = quiet_idx;
    }

    #[allow(clippy::too_many_lines, clippy::cognitive_complexity)]
    fn search_quiets(
        &mut self,
        st: &mut NodeSt,
        pb: &mut PlyBuffers,
        quiet_tried: &mut [MaybeUninit<MovePair>; params::QUIETS_TRACKED_MAX],
    ) -> ControlFlow<i32> {
        let mut alpha = st.alpha;
        let mut best_packed = st.best_packed;
        let mut tt_flag = st.tt_flag;
        let mut searched = st.searched;
        let move_idx = st.move_idx;
        let mut quiet_idx = st.quiet_idx;
        let mut quiet_tried_n = st.quiet_tried_n;
        let d = st.d;
        let beta = st.beta;
        let static_eval = st.static_eval;
        let in_check = st.in_check;
        let iid_move = st.iid_move;
        let stm = st.stm;
        let _ = st.init_alpha;
        let values = ordering::piece_vals();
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
            // No quiets does NOT mean no legal moves: stage 1 may have searched
            // captures. Only a node with neither captures nor quiets is a loss.
            if pb.moves.is_empty() && pb.caps.is_empty() {
                return ControlFlow::Break(-(MATE_SCORE - self.ply as i32));
            }
            pb.scored.clear();
            for (i, m) in pb.moves.iter().enumerate() {
                let packed = ordering::m_pack(m);
                let hist = if self.cfg.history_heuristic() {
                    self.heur
                        .history_score(m.from_sq as usize, m.to_sq as usize, stm)
                } else {
                    0
                };
                let cntr = if self.cfg.counter_moves() {
                    self.heur.counter_score(self.prev_move, packed)
                } else {
                    0
                };
                let order_ctx = ordering::MoveOrderCtx {
                    cfg: self.cfg,
                    heur: self.heur,
                    tt_move: iid_move,
                    depth: d,
                    values,
                };
                let s = ordering::score_quiet(order_ctx, m, hist, cntr);
                pb.scored.push((s, i as u32, packed));
            }
            let n_quiets = pb.scored.len();
            let improving = static_eval > alpha;
            let lmp_n = if self.cfg.late_move_pruning() {
                let lmp_base = params::lmp_base(d, improving);
                (lmp_base * (1 + n_quiets / params::LMP_BRANCH_SCALE))
                    .min(n_quiets)
                    .min(params::LMP_MAX)
            } else {
                n_quiets
            };
            let select_n = lmp_n;
            if select_n > 1 && pb.scored.len() > select_n {
                // Bounded top-N selection: one O(n) partition keeps the best
                // `select_n` moves, then only that prefix is ordered. Sorting
                // the retained prefix is required for correctness of the
                // ordering: `select_nth_unstable_by` leaves the partition
                // unordered, so without it the best quiet is not searched
                // first (it could be anywhere in the prefix). The prefix is at
                // most `LMP_MAX` (64) elements, so this stays O(n).
                pb.scored
                    .select_nth_unstable_by(select_n - 1, |a, b| b.0.cmp(&a.0));
                pb.scored[..select_n].sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
            } else {
                pb.scored.sort_unstable_by_key(|e| std::cmp::Reverse(e.0));
            }

            for &(order_score, idx, packed) in &pb.scored {
                let idx = idx as usize;
                // cur_move = count of quiets searched so far; only moves that are
                // actually searched consume a slot (the increment is after any
                // pruning continue).
                let cur_move = quiet_idx;
                if cur_move >= lmp_n && !in_check && searched {
                    break;
                }
                if cur_move > 0 && self.abort_requested() {
                    break;
                }
                // ── TRUE SINGULAR EXTENSION ────────────────────────
                // The move under TT verification (`skip_move`) is excluded from
                // this re-search: it must be challenged by the moves actually
                // searched here instead of being assumed from the TT entry.
                // Like the futility prune, a skip does not consume a quiet slot.
                if self.skip_move != 0 && packed == self.skip_move {
                    continue;
                }
                // ── QUIET FUTILITY PRUNING (depth ≤ 2) ────────────
                if self.cfg.futility()
                    && d <= params::QUIET_FUTILITY_MAX_DEPTH
                    && !in_check
                    && cur_move > 0
                    && order_score < params::TACTICAL_BASE_SCORE
                    && params::mate_gate_ok(alpha)
                    && static_eval + params::quiet_futility_margin(d) <= alpha
                {
                    continue;
                }
                let m = &pb.moves[idx];
                self.board.apply_move(m);
                // Every pseudo-legal move is legal in Taikyoku (no check): consume
                // a quiet slot now, before the search.
                quiet_idx += 1;
                searched = true;
                if order_score < params::TACTICAL_BASE_SCORE && quiet_tried_n < quiet_tried.len() {
                    quiet_tried[quiet_tried_n] = MaybeUninit::new((m.from_sq, m.to_sq));
                    quiet_tried_n += 1;
                }
                // True singular extension is handled at node scope (see `run`):
                // the TT move under verification is excluded before the loop, so
                // no per-move depth bump is needed here anymore.
                let reduction = if self.cfg.late_move_reductions()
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
                    let soften = if self.cfg.history_heuristic() {
                        params::lmr_history_soften(self.heur.history_score(
                            m.from_sq as usize,
                            m.to_sq as usize,
                            stm,
                        ))
                    } else {
                        0
                    };
                    (base + depth_factor).saturating_sub(soften)
                } else {
                    0
                };
                let new_d = d.saturating_sub(1 + reduction);
                // Repetition avoidance: a quiet that returns to a seen position
                // ends the game as a draw (three-fold repetition) — short-circuit
                // to the draw score instead of walking the repetition loop.
                let repetition_draw = self.board.repetition_reached();
                let score = if repetition_draw {
                    0
                } else if cur_move == 0 {
                    -self.pvs_child(new_d, -beta, -alpha, packed)
                } else if reduction > 0 {
                    let nw = -self.pvs_child(new_d, -alpha - 1, -alpha, packed);
                    if nw > alpha && nw < beta {
                        -self.pvs_child(d.saturating_sub(1), -beta, -alpha, packed)
                    } else {
                        nw
                    }
                } else {
                    let nw = -self.pvs_child(new_d, -alpha - 1, -alpha, packed);
                    if nw > alpha && nw < beta {
                        -self.pvs_child(new_d, -beta, -alpha, packed)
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
                        if self.cfg.killer_moves() {
                            self.heur.killer_store(d, packed);
                        }
                        if self.cfg.history_heuristic() {
                            self.heur
                                .history_store(m.from_sq as usize, m.to_sq as usize, d, stm);
                        }
                    }
                    if self.cfg.counter_moves() && self.prev_move != 0 {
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
        // Never store after a stop/deadline: the score is partial and would
        // poison later probes. Mate scores are made ply-independent first.
        st.alpha = alpha;
        st.best_packed = best_packed;
        st.tt_flag = tt_flag;
        st.searched = searched;
        st.move_idx = move_idx;
        st.quiet_tried_n = quiet_tried_n;
        st.d = d;
        ControlFlow::Continue(())
    }
}

pub(crate) struct PvsRun<'a> {
    pub board: &'a mut Board,
    pub depth: u32,
    pub alpha: i32,
    pub beta: i32,
    pub nodes: &'a mut u64,
    pub deadline: Option<Instant>,
    pub ply: u32,
    pub prev_move: u32,
    pub stop: &'a AtomicBool,
    pub pool: &'a mut SearchPool,
    pub tt: &'a TtSnapshot,
    pub heur: &'a mut Heuristics,
    pub cfg: SearchConfig,
}

/// Entry point used by the root search, which owns the stop flag, the scratch
/// pool, the transposition table and the heuristic tables so all four survive
/// across moves and iterations.
pub(crate) fn pvs_with_pool(run: PvsRun<'_>) -> i32 {
    let PvsRun {
        board,
        depth,
        alpha,
        beta,
        nodes,
        deadline,
        ply,
        prev_move,
        stop,
        pool,
        tt,
        heur,
        cfg,
    } = run;
    let mut ctx = Ctx {
        cfg,
        board,
        nodes,
        deadline,
        ply,
        tt_cutoff_ok: true,
        null_move_ok: true,
        prev_move,
        stop,
        pool,
        tt,
        heur,
        skip_move: 0,
    };
    ctx.run(depth, alpha, beta)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut_score(stored: i32, ply: u32) -> i32 {
        let mut board = Board::new();
        board.setup_initial();
        let tt = tt::Tt::new();
        tt.resize_mb(1);
        let hash = board.tt_key();
        tt.store(
            hash,
            tt::TTEntry {
                score: stored,
                depth: 5,
                flag: 0,
                generation: 0,
                best_move: 0,
                in_check: false,
            },
        );
        let tt_snapshot = tt.snapshot();
        let mut nodes = 0u64;
        let mut pool = SearchPool::new();
        let mut heur = Heuristics::new();
        let stop = AtomicBool::new(false);
        pvs_with_pool(PvsRun {
            board: &mut board,
            depth: 3,
            alpha: 0,
            beta: 1,
            nodes: &mut nodes,
            deadline: None,
            ply,
            prev_move: 0,
            stop: &stop,
            pool: &mut pool,
            tt: &tt_snapshot,
            heur: &mut heur,
            cfg: SearchConfig::production(),
        })
    }

    #[test]
    fn tt_cutoff_returns_stored_score_at_a_non_pv_node() {
        assert_eq!(cut_score(1234, 0), 1234);
    }

    #[test]
    fn tt_cutoff_converts_a_mate_score_to_the_current_ply() {
        assert_eq!(cut_score(MATE_SCORE, 5), MATE_SCORE - 5);
    }

    #[test]
    fn no_tt_store_after_the_deadline_expires() {
        let mut board = Board::new();
        board.setup_initial();
        let tt = tt::Tt::new();
        tt.resize_mb(1);
        let tt_snapshot = tt.snapshot();
        let hash = board.tt_key();
        let mut nodes = 0u64;
        let mut pool = SearchPool::new();
        let mut heur = Heuristics::new();
        let stop = AtomicBool::new(false);
        // Depth 1 keeps the aborted search bounded. The deadline is already in
        // the past, so the store guard must reject every partial score even
        // though the move loops may still explore a few children.
        let deadline = Some(Instant::now());
        let _ = pvs_with_pool(PvsRun {
            board: &mut board,
            depth: 1,
            alpha: -MATE_SCORE - 1,
            beta: MATE_SCORE + 1,
            nodes: &mut nodes,
            deadline,
            ply: 0,
            prev_move: 0,
            stop: &stop,
            pool: &mut pool,
            tt: &tt_snapshot,
            heur: &mut heur,
            cfg: SearchConfig::production(),
        });
        assert!(
            nodes > 1,
            "the node must have searched at least one move (nodes={nodes})"
        );
        assert!(
            stop.load(Ordering::Relaxed),
            "an expired deadline must publish the sticky stop flag"
        );
        assert!(
            nodes <= 256,
            "the abort must unwind the 36x36 move loops promptly (nodes={nodes})"
        );
        assert!(
            tt.probe(hash).is_none(),
            "a partial score must not be stored after the deadline"
        );
    }
}
