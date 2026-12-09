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

//! Root search: one iteration at a fixed depth, with aspiration-window
//! refinement around the previous iteration's best score.
//!
//! ## Root move list caching
//! Full root breadth: ALL root moves are ranked and searched every iteration
//! (~500+). The root is a single node, so the list is a negligible fraction of
//! the tree, and a narrow root beam would discard most candidate moves.
//! Internal nodes keep their own beams, so depth is preserved by pruning
//! BELOW the root.
//!
//! What the root must NOT do is rebuild that list from scratch every
//! iteration. It used to: each iteration generated the captures, scored and
//! sorted them, then generated the ~700 quiets, scored and sorted those too —
//! four `Vec` allocations plus ~`1_400` ordering-score computations per
//! iteration, repeated for every depth. [`RootState`] instead caches the move
//! list for the position and keeps a best-first permutation across
//! iterations: iteration *n+1* searches the moves in the order that iteration
//! *n* proved good, so the alpha-beta window is tightened as early as
//! possible and no move list is ever regenerated (unless the root position
//! itself changed).

use super::ScoredMove;
use super::buffers::SearchPool;
use super::heuristics::Heuristics;
use super::ordering::{self, piece_vals};
use super::params::{self, SearchConfig};
use super::pvs;
use super::tt::TtSnapshot;
use crate::board::Board;
use crate::eval::{MATE_SCORE, evaluate};
use crate::movegen::generate_pseudo_legal_moves_into;
use crate::types::Move;
use std::sync::atomic::AtomicBool;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Cached root move list plus the ordering carried over from the previous
/// iteration. Owned by the searcher, so the buffers survive for the whole
/// iterative-deepening loop (a caller that keeps one between moves — e.g. a
/// future Lazy SMP master — gets the same benefit).
pub(crate) struct RootState {
    /// Zobrist hash of the position the list was built for.
    hash: u64,
    /// Every pseudo-legal root move, in generation order.
    moves: Vec<Move>,
    /// Last known score per move (`moves[i]`), used as the ordering key.
    scores: Vec<i32>,
    /// Permutation of `moves`, best first.
    order: Vec<u32>,
    /// Root moves that immediately complete a threefold repetition.
    repetition_moves: Vec<bool>,
    /// True if at least one root move continues the game.
    has_non_repetition_move: bool,
    /// Optional packed-move whitelist (`go searchmoves`). A change forces a
    /// rebuild of the cached list.
    filter: Option<Vec<u32>>,
}

#[derive(Clone, Copy)]
pub(crate) struct RootPrep<'a> {
    pub tt_move: u32,
    pub depth: u32,
    pub root_hint: Option<u32>,
    pub heur: &'a Heuristics,
    pub order_offset: usize,
    pub cfg: SearchConfig,
}

impl RootState {
    pub fn new() -> Self {
        RootState {
            hash: 0,
            moves: Vec::new(),
            scores: Vec::new(),
            order: Vec::new(),
            repetition_moves: Vec::new(),
            has_non_repetition_move: false,
            filter: None,
        }
    }

    /// Restrict the root moves to `filter` (packed keys). `None` clears it.
    pub fn set_filter(&mut self, filter: Option<Vec<u32>>) {
        if self.filter != filter {
            self.hash = 0; // force regeneration on the next prepare()
        }
        self.filter = filter;
    }

    /// Best `n` root moves with their last-known scores, for analysis UI.
    pub(crate) fn best_n(&self, n: usize) -> Vec<ScoredMove> {
        let mut indices: Vec<usize> = (0..self.moves.len()).collect();
        indices.sort_by(|a, b| self.scores[*b].cmp(&self.scores[*a]));
        indices
            .into_iter()
            .filter(|&i| !self.has_non_repetition_move || !self.repetition_moves[i])
            .take(n)
            .map(|i| (self.moves[i], self.scores[i]))
            .collect()
    }

    /// Rebuild the list if the root position changed; otherwise keep the list
    /// and the ordering produced by the previous iteration.
    fn prepare(&mut self, board: &mut Board, ctx: RootPrep<'_>) {
        let tt_move = ctx.tt_move;
        let depth = ctx.depth;
        let root_hint = ctx.root_hint;
        let heur = ctx.heur;
        let order_offset = ctx.order_offset;
        let cfg = ctx.cfg;
        if self.hash != board.hash || self.moves.is_empty() {
            self.hash = board.hash;
            generate_pseudo_legal_moves_into(&mut self.moves, board);
            if let Some(filter) = &self.filter {
                self.moves.retain(|m| filter.contains(&ordering::m_pack(m)));
                if self.moves.is_empty() {
                    // No requested move is legal here: search everything
                    // rather than reporting a bogus "no legal moves" loss.
                    generate_pseudo_legal_moves_into(&mut self.moves, board);
                }
            }
            self.scores.clear();
            self.scores.resize(self.moves.len(), 0);
            let stm = board.side_to_move;
            let values = ordering::piece_vals();
            for (i, m) in self.moves.iter().enumerate() {
                let packed = ordering::m_pack(m);
                let hist = if cfg.history_heuristic() {
                    heur.history_score(m.from_sq as usize, m.to_sq as usize, stm)
                } else {
                    0
                };
                let order_ctx = ordering::MoveOrderCtx {
                    cfg,
                    heur,
                    tt_move,
                    depth,
                    values,
                };
                let mut s = ordering::score_move(order_ctx, m, hist, 0);
                if root_hint == Some(packed) {
                    s += params::ROOT_HINT_SCORE;
                }
                self.scores[i] = s;
            }
        }
        self.repetition_moves.clear();
        self.has_non_repetition_move = false;
        for m in self.moves.iter().copied() {
            board.apply_move(&m);
            let repeats = board.repetition_reached();
            board.undo_move();
            self.repetition_moves.push(repeats);
            self.has_non_repetition_move |= !repeats;
        }
        self.order.clear();
        self.order.extend(0..self.moves.len() as u32);
        self.sort_best_first();
        // Lazy SMP diversity: worker `i` starts from a different point in the
        // (still best-first sorted) list. The master keeps offset 0, so its own
        // ordering — and therefore its result quality — is unaffected.
        if order_offset > 0 && !self.order.is_empty() {
            let by = order_offset % self.order.len();
            self.order.rotate_left(by);
        }
    }

    /// Stable descending sort by cached score: the best move of the last
    /// iteration is searched first, which is what makes the root alpha-beta
    /// window as tight as it can be from move one.
    fn sort_best_first(&mut self) {
        let scores = &self.scores;
        self.order
            .sort_by(|&a, &b| scores[b as usize].cmp(&scores[a as usize]));
    }
}

/// Root-search bookkeeping shared by every root move of one iteration.
pub(crate) struct RootCtx<'a> {
    /// Technique on/off switches (see [`super::params::SearchConfig`]).
    pub cfg: SearchConfig,
    pub nodes: &'a mut u64,
    pub deadline: Option<Instant>,
    pub stop: &'a AtomicBool,
    pub pool: &'a mut SearchPool,
    pub root: &'a mut RootState,
    /// Search-scoped, lock-free view of the owning searcher's transposition
    /// table (the table itself is shared by SMP workers).
    pub tt: &'a TtSnapshot,
    /// Heuristic tables of the owning searcher (one set per worker).
    pub heur: &'a mut Heuristics,
    /// Root move list rotation: 0 for the master, `i` for Lazy SMP worker `i`.
    pub order_offset: usize,
}

/// Running best-move state during a root iteration.
struct RootSearchState<'a> {
    best_score: i32,
    best_move: &'a mut Option<Move>,
    root_beta: i32,
}

/// Per-move context for one root search.
struct RootMoveCtx {
    rank: usize,
    idx: usize,
    best_score: i32,
    root_alpha: i32,
}

/// Context shared while searching the root moves of one iteration.
struct RootSearch<'a> {
    board: &'a mut Board,
    deadline: Option<Instant>,
    stop: &'a AtomicBool,
    nodes: &'a mut u64,
    pool: &'a mut SearchPool,
    tt: &'a TtSnapshot,
    heur: &'a mut Heuristics,
    cfg: SearchConfig,
}

impl RootSearch<'_> {
    /// Warm the TT with a shallower full-window search before the real iteration.
    fn warm_up(&mut self, depth: u32) {
        let _ = pvs::pvs_with_pool(pvs::PvsRun {
            board: self.board,
            depth: depth - 2,
            alpha: -MATE_SCORE - 1,
            beta: MATE_SCORE + 1,
            nodes: self.nodes,
            deadline: self.deadline,
            ply: 0,
            prev_move: 0,
            stop: self.stop,
            pool: self.pool,
            tt: self.tt,
            heur: self.heur,
            cfg: self.cfg,
        });
    }

    /// Search one ranked root move, update the running best, and report
    /// whether the beta cutoff ended the iteration.
    fn search_rank(
        &mut self,
        root: &mut RootState,
        depth: u32,
        ctx: &mut RootMoveCtx,
        state: &mut RootSearchState<'_>,
    ) -> bool {
        let idx = ctx.idx;
        let m = root.moves[idx];
        let packed = ordering::m_pack(&m);
        self.board.apply_move(&m);
        *self.nodes += 1;
        ctx.best_score = state.best_score;
        let score = self.search_move(depth, packed, ctx);
        if score > state.best_score {
            state.best_score = score;
            *state.best_move = Some(m);
        }
        root.scores[idx] = score;
        self.board.undo_move();
        state.best_score >= state.root_beta
    }

    /// Search one root move with PVS and window refinement. Returns its score.
    fn search_move(&mut self, depth: u32, packed: u32, ctx: &RootMoveCtx) -> i32 {
        let (rank, best_score, root_alpha) = (ctx.rank, ctx.best_score, ctx.root_alpha);
        let (sa, sb) = if rank == 0 && best_score > root_alpha + params::ROOT_WINDOW_REFINE_GATE {
            (
                best_score - params::ROOT_WINDOW_REFINE,
                best_score + params::ROOT_WINDOW_REFINE,
            )
        } else {
            (-MATE_SCORE - 1, -best_score.max(-MATE_SCORE - 1))
        };
        let mut search = |a: i32, b: i32| {
            pvs::pvs_with_pool(pvs::PvsRun {
                board: self.board,
                depth: depth - 1,
                alpha: a,
                beta: b,
                nodes: self.nodes,
                deadline: self.deadline,
                ply: 0,
                prev_move: packed,
                stop: self.stop,
                pool: self.pool,
                tt: self.tt,
                heur: self.heur,
                cfg: self.cfg,
            })
        };
        let score = if rank == 0 {
            -search(sa, sb)
        } else {
            let nw = -search(-sa - 1, -sa);
            if nw > sa && nw < sb {
                -search(-sb, -sa)
            } else {
                nw
            }
        };
        if score <= sa || score >= sb {
            -search(-MATE_SCORE - 1, -best_score.max(-MATE_SCORE - 1))
        } else {
            score
        }
    }
}

/// Static-eval-only result for a zero-depth root search.
fn zero_depth_result(board: &Board) -> super::SearchResult {
    super::SearchResult {
        best_move: None,
        score: evaluate(board),
        nodes: 1,
        time_ms: 0,
    }
}

/// Result when the position has no legal root move (SPEC §7.3: a loss).
fn no_moves_result(depth: u32, nodes: u64, start: Instant) -> super::SearchResult {
    super::SearchResult {
        best_move: None,
        score: -(MATE_SCORE - depth as i32),
        nodes,
        time_ms: start.elapsed().as_millis() as u64,
    }
}

/// Aspiration window for a root iteration.
pub(crate) type RootWindow = (i32, i32);

/// Short-circuit a root search that is already over (loss) or only needs a
/// static evaluation (depth 0). Returns `None` when the root must be searched.
fn root_short_circuit(
    board: &mut Board,
    depth: u32,
    rc: &mut RootCtx,
    start: Instant,
) -> Option<super::SearchResult> {
    if board.game_result().is_some() {
        let score = pvs::pvs_with_pool(pvs::PvsRun {
            board,
            depth,
            alpha: -MATE_SCORE - 1,
            beta: MATE_SCORE + 1,
            nodes: rc.nodes,
            deadline: rc.deadline,
            ply: 0,
            prev_move: 0,
            stop: rc.stop,
            pool: rc.pool,
            tt: rc.tt,
            heur: rc.heur,
            cfg: rc.cfg,
        });
        return Some(super::SearchResult {
            best_move: None,
            score,
            nodes: *rc.nodes,
            time_ms: start.elapsed().as_millis() as u64,
        });
    }
    if depth == 0 {
        return Some(zero_depth_result(board));
    }
    None
}

pub(crate) fn search_root_window(
    board: &mut Board,
    depth: u32,
    rc: &mut RootCtx,
    root_hint: Option<u32>,
    window: RootWindow,
) -> super::SearchResult {
    let (root_alpha, root_beta) = window;
    let start = Instant::now();
    piece_vals();
    if let Some(result) = root_short_circuit(board, depth, rc, start) {
        return result;
    }
    let (deadline, stop, order_offset, cfg) = (rc.deadline, rc.stop, rc.order_offset, rc.cfg);
    let (nodes, pool, root, tt, heur) = (
        &mut *rc.nodes,
        &mut *rc.pool,
        &mut *rc.root,
        rc.tt,
        &mut *rc.heur,
    );
    let mut best_move = None;
    let mut best_score = -MATE_SCORE - 1;
    let root_tt_move = tt.probe(board.tt_key()).map_or(0, |e| e.best_move);
    // A depth-2 preliminary search warms the TT and the move ordering.
    if depth > 2 {
        RootSearch {
            board,
            deadline,
            stop,
            nodes,
            pool,
            tt,
            heur,
            cfg,
        }
        .warm_up(depth);
    }

    // ── ROOT MOVE LIST (cached across iterations) ──────────────
    // Rebuilt only when the root position changed; otherwise the moves keep
    // the order the previous iteration discovered, which is the best possible
    // move ordering for the root (the returned best move is tried first).
    root.prepare(
        board,
        RootPrep {
            tt_move: root_tt_move,
            depth,
            root_hint,
            heur,
            order_offset,
            cfg,
        },
    );
    if root.moves.is_empty() {
        return no_moves_result(depth, *nodes, start);
    }

    // ── SEARCH EVERY ROOT MOVE, BEST-FIRST ─────────────────────
    // The list is not regenerated and not re-scored here: it comes from the
    // cache, already ordered by the previous iteration's results. Captures
    // naturally sort ahead of quiets because they scored higher last time (and
    // MVV-LVA seeded them on the first iteration), so the historical
    // "captures first" staging is preserved without a second generation pass.
    // (The material-delta fast path above is disabled by default, so every
    // depth from 1 upwards runs this loop — no per-depth branch is needed.)
    let mut scan = RootMoveScan {
        board,
        root,
        tt,
        heur,
        pool,
        nodes,
        deadline,
        stop,
        cfg,
        depth,
        root_alpha,
        root_beta,
    };
    best_score = search_root_moves(&mut scan, best_score, &mut best_move);
    root.sort_best_first();

    if best_move.is_none() {
        // Budget/stop expired before scoring any move: return the first
        // ordered move with the static score (None would mean "no moves").
        if let Some((m, s)) = fallback_move(root, board) {
            best_move = Some(m);
            best_score = s;
        }
    } else if best_score.abs() > MATE_SCORE {
        // A budget/stop expiry inside the first root move makes PVS return its
        // alpha abort value; negamax then flips `-MATE_SCORE - 1` into the
        // impossible `+MATE_SCORE + 1`. Real mate scores are strictly inside
        // ±MATE_SCORE, so report the static fallback instead of a phantom mate
        // (which the USI front-end would print as `score mate N`).
        best_score = evaluate(board);
    }
    make_result(best_move, best_score, *nodes, start)
}

struct RootMoveScan<'a> {
    board: &'a mut Board,
    root: &'a mut RootState,
    tt: &'a TtSnapshot,
    heur: &'a mut Heuristics,
    pool: &'a mut SearchPool,
    nodes: &'a mut u64,
    deadline: Option<Instant>,
    stop: &'a AtomicBool,
    cfg: SearchConfig,
    depth: u32,
    root_alpha: i32,
    root_beta: i32,
}

/// Search every cached root move in best-first order until a cutoff or a
/// stop/deadline. Returns the final best score and fills `best_move`.
fn search_root_moves(
    scan: &mut RootMoveScan<'_>,
    mut best_score: i32,
    best_move: &mut Option<Move>,
) -> i32 {
    let depth = scan.depth;
    let root_alpha = scan.root_alpha;
    let root_beta = scan.root_beta;
    let board = &mut *scan.board;
    let root = &mut *scan.root;
    let tt = scan.tt;
    let heur = &mut *scan.heur;
    let pool = &mut *scan.pool;
    let nodes = &mut *scan.nodes;
    let deadline = scan.deadline;
    let stop = scan.stop;
    let cfg = scan.cfg;
    let mut searched = 0;
    for rank in 0..root.moves.len() {
        if deadline.is_some_and(|dl| Instant::now() >= dl)
            || stop.load(std::sync::atomic::Ordering::Relaxed)
            || (cfg.node_limit != 0 && *nodes >= cfg.node_limit)
        {
            break;
        }
        let idx = root.order[rank] as usize;
        if root.has_non_repetition_move && root.repetition_moves[idx] {
            continue;
        }
        let mut rs = RootSearch {
            board,
            deadline,
            stop,
            nodes,
            pool,
            tt,
            heur,
            cfg,
        };
        let mut state = RootSearchState {
            best_score,
            best_move,
            root_beta,
        };
        let mut move_ctx = RootMoveCtx {
            rank: searched,
            idx,
            best_score,
            root_alpha,
        };
        let cutoff = rs.search_rank(root, depth, &mut move_ctx, &mut state);
        searched += 1;
        best_score = state.best_score;
        if cutoff {
            break;
        }
    }
    best_score
}

/// A best-guess move and its static score.
type Fallback = (Move, i32);

fn fallback_move(root: &RootState, board: &Board) -> Option<Fallback> {
    let i = root
        .order
        .iter()
        .map(|&i| i as usize)
        .find(|&i| !root.has_non_repetition_move || !root.repetition_moves[i])?;
    Some((root.moves[i], evaluate(board)))
}

fn make_result(
    best_move: Option<Move>,
    score: i32,
    nodes: u64,
    start: Instant,
) -> super::SearchResult {
    super::SearchResult {
        best_move,
        score,
        nodes,
        time_ms: start.elapsed().as_millis() as u64,
    }
}
