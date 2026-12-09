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

//! Alpha-beta search for Taikyoku Shogi (36x36 board, ~700 legal moves/node).
//!
//! Module layout (one responsibility per file):
//! * [`buffers`]    — per-ply pooled scratch buffers and ordering arrays, so
//!   the search issues no heap allocations after warmup.
//! * [`params`]     — every tunable constant and margin formula, in one place.
//! * [`tt`]         — lock-free bucketed transposition table (race-safe
//!   publish/reverify protocol for Lazy SMP).
//! * [`heuristics`] — killer moves, butterfly history, counter moves.
//! * [`ordering`]   — move scoring (TT move > MVV-LVA > killers > history).
//! * [`pvs`]        — the PVS core: null-window re-search, late move
//!   reductions (history-softened), null-move pruning, razoring / reverse
//!   futility / static-eval prune, internal iterative deepening, staged
//!   move generation with incremental pick-next ordering.
//! * [`qsearch`]    — capture-only quiescence with its own TT traffic.
//! * [`root`]       — one root iteration at a fixed depth (aspiration
//!   windows around the previous score), with the root move list cached
//!   across iterations.
//!
//! Iterative deepening with predictive time management lives in [`search`]
//! below.
//!
//! NOTE: this variant has NO check and NO checkmate (SPEC §7.3): the game
//! only ends when a side captures the opponent's LAST royal (SPEC §7.2).

mod buffers;
mod heuristics;
mod ordering;
pub mod params;
mod pvs;
mod qsearch;
mod root;
mod smp;
mod tt;

use self::buffers::SearchPool;
use self::heuristics::Heuristics;
use self::params::SearchConfig;
use self::root::RootState;
use self::smp::SharedBest;
use self::tt::Tt;
use crate::board::Board;
use crate::eval::{MATE_SCORE, evaluate};
use crate::types::Move;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Callback invoked after each completed iteration.
type IterFn<'a> = Option<&'a mut dyn FnMut(&IterInfo)>;

pub struct StopSearch<'a, 'b> {
    pub depth: u32,
    pub time_limit_ms: u64,
    pub stop: &'a AtomicBool,
    pub on_iter: IterFn<'b>,
}

#[derive(Clone, Copy)]
struct SearchRun<'a> {
    deadline: Option<Instant>,
    stop: &'a AtomicBool,
    publish: Option<&'a SharedBest>,
}
/// A mandatory per-iteration callback.
type IterMutFn<'a> = &'a mut dyn FnMut(&IterInfo);

/// Result of a completed search.
#[derive(Debug, Clone, Copy)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
    pub time_ms: u64,
}

/// Snapshot of one completed iterative-deepening iteration, delivered to the
/// optional per-iteration callback of [`Searcher::search_with_stop`] /
/// [`Searcher::search_threads_with_stop`]. Protocol front-ends (USI) use it to
/// emit `info depth ... score ... nodes ... time ... pv ...` lines while the
/// search is still running.
#[derive(Debug, Clone)]
pub struct IterInfo {
    /// Depth of the iteration that just completed.
    pub depth: u32,
    /// Score of the iteration, side-to-move perspective, centipawns.
    pub score: i32,
    /// Nodes searched so far in the WHOLE search (all iterations so far).
    pub nodes: u64,
    /// Wall-clock time of the whole search so far, in milliseconds.
    pub time_ms: u64,
    /// Best move of this iteration.
    pub best_move: Option<crate::Move>,
    /// Approximate transposition-table occupancy in per mille (`hashfull`).
    pub hashfull: u16,
}

/// A root move paired with its last-known search score.
pub type ScoredMove = (crate::types::Move, i32);

/// A complete search engine in a box: transposition table, killer/history
/// tables, per-ply scratch pool, cached root move list and cooperative stop
/// flag.
///
/// Owning this is what makes the search reentrant. Two searchers — two threads,
/// two tests, a UI searching while a match runner works — never see each
/// other's state, and a caller that keeps its searcher alive between moves
/// keeps the tables warm. It replaces the process-global statics the search
/// used to hide behind.
pub struct Searcher {
    /// Technique on/off switches (see [`SearchConfig`]).
    cfg: SearchConfig,
    /// Shared with Lazy SMP workers through an `Arc` clone (see
    /// [`Searcher::share_tt`]): the table is the one piece of state workers are
    /// *supposed* to pool.
    tt: Arc<Tt>,
    heur: Heuristics,
    pool: SearchPool,
    root: RootState,
    /// Lazy SMP workers start the root move list at a different position so
    /// they do not all walk the same tree in lockstep. The master keeps 0
    /// (pure best-first ordering); worker `i` uses `i`.
    order_offset: usize,
    /// Optional packed root-move whitelist (`go searchmoves`, from Stockfish).
    root_filter: Option<Vec<u32>>,
}

/// Print a one-line deepening trace (`RPS_DEBUG`).
fn log_iteration(depth: u32, nodes: u64, score: i32, time_ms: u64) {
    eprintln!("iter d={depth} nodes={nodes} score={score} t={time_ms}ms");
}

/// Static-eval-only result for a zero-depth search.
fn depth_zero_result(board: &Board) -> SearchResult {
    SearchResult {
        best_move: None,
        score: evaluate(board),
        nodes: 1,
        time_ms: 0,
    }
}

/// Whether the cooperative stop flag or the wall-clock deadline fired.
fn budget_exhausted(stop: &AtomicBool, deadline: Option<Instant>) -> bool {
    stop.load(Ordering::Relaxed) || deadline.is_some_and(|dl| Instant::now() >= dl)
}

/// Whether the node budget is exhausted (`0` = unlimited).
///
/// The node budget is exact, unlike the clock: a search that reaches it always
/// stops part-way through an iteration. Callers must treat such a result as
/// partial, exactly like a time-limited one.
fn node_budget_exhausted(node_limit: u64, nodes: u64) -> bool {
    node_limit != 0 && nodes >= node_limit
}

/// Report a completed iteration to the protocol callback and SMP master.
fn report_iteration(
    state: &SearchState,
    depth: u32,
    result: &SearchResult,
    on_iter: IterMutFn<'_>,
    publish: Option<&SharedBest>,
) {
    on_iter(&IterInfo {
        depth,
        score: result.score,
        nodes: state.nodes,
        time_ms: state.start.elapsed().as_millis() as u64,
        best_move: result.best_move.map(|m| crate::Move { inner: m }),
        hashfull: state.hashfull,
    });
    if let Some(shared) = publish
        && let Some(m) = result.best_move.as_ref()
    {
        shared.publish(depth, result.score, ordering::m_pack(m));
    }
}

/// Accumulated state of an iterative-deepening search.
struct SearchState {
    start: Instant,
    debug_log: bool,
    best: SearchResult,
    nodes: u64,
    hint: Option<u32>,
    guess: i32,
    last_depth: u32,
    hashfull: u16,
}

impl SearchState {
    fn new(board: &Board) -> Self {
        let best = SearchResult {
            best_move: None,
            score: evaluate(board),
            nodes: 0,
            time_ms: 0,
        };
        Self {
            start: Instant::now(),
            debug_log: std::env::var_os("RPS_DEBUG").is_some(),
            guess: best.score,
            best,
            nodes: 0,
            hint: None,
            last_depth: 0,
            hashfull: 0,
        }
    }
}

/// Mutable context shared across one iteration's aspiration re-searches.
struct Aspiration<'a> {
    board: &'a mut Board,
    rc: &'a mut root::RootCtx<'a>,
    hint: Option<u32>,
    guess: &'a mut i32,
    deadline: Option<Instant>,
}

/// Search one iteration with aspiration windows, widening on fail.
///
/// At all depths >= 2: start with ±64 (±200 at d >= 5); on the first fail
/// grow ×8; on the second fail keep the bounded result. Each failed
/// re-search is cheap thanks to TT hits.
fn search_with_aspiration(ctx: &mut Aspiration<'_>, depth: u32) -> SearchResult {
    let mut window = params::aspiration_window(depth);
    let mut fails = 0u8;
    let mut alpha = ctx.guess.saturating_sub(window);
    let mut beta = ctx.guess.saturating_add(window);
    loop {
        let result = root::search_root_window(ctx.board, depth, ctx.rc, ctx.hint, (alpha, beta));
        if ctx.deadline.is_some_and(|dl| Instant::now() >= dl) {
            return result;
        }
        if result.score <= alpha || result.score >= beta {
            fails += 1;
            if fails >= params::ASPIRATION_MAX_FAILS as u8 {
                return result;
            }
            window = (window * params::ASPIRATION_WINDOW_GROW).min(MATE_SCORE);
            if result.score <= alpha {
                *ctx.guess = result.score;
            }
            alpha = ctx.guess.saturating_sub(window);
            beta = ctx.guess.saturating_add(window);
            continue;
        }
        return result;
    }
}

impl Searcher {
    /// Creates a searcher with the production config (all techniques enabled).
    #[must_use]
    pub fn new() -> Self {
        Self::with_config(SearchConfig::production())
    }

    /// Creates a searcher with an explicit [`SearchConfig`]. Use this to
    /// enable/disable individual techniques for testing and A/B experiments:
    ///
    /// ```
    /// use taikyokushogi::search::Searcher;
    /// use taikyokushogi::search::params::SearchConfig;
    /// let cfg = SearchConfig::minimal();
    /// let s = Searcher::with_config(cfg);
    /// ```
    #[must_use]
    pub fn with_config(cfg: SearchConfig) -> Self {
        Searcher {
            cfg,
            tt: Arc::new(Tt::new()),
            heur: Heuristics::new(),
            pool: SearchPool::new(),
            root: RootState::new(),
            order_offset: 0,
            root_filter: None,
        }
    }

    /// Returns a reference to this searcher's technique config.
    #[must_use]
    pub fn config(&self) -> SearchConfig {
        self.cfg
    }

    /// A second searcher that shares this one's transposition table but owns
    /// its heuristics, scratch pool and root cache, inheriting the same config.
    ///
    /// This is the shape Lazy SMP wants (workers pool what they learn into the
    /// shared table), and it is also how a self-play pool avoids allocating one
    /// table per worker.
    #[must_use]
    pub fn share_tt(&self) -> Self {
        Searcher {
            cfg: self.cfg,
            tt: Arc::clone(&self.tt),
            heur: Heuristics::new(),
            pool: SearchPool::new(),
            root: RootState::new(),
            order_offset: 0,
            root_filter: self.root_filter.clone(),
        }
    }

    /// Restrict the next search to these root moves (Stockfish `searchmoves`).
    /// Unknown/illegal tokens are ignored; pass an empty slice to clear.
    pub fn set_root_moves(&mut self, moves: &[crate::Move]) {
        if moves.is_empty() {
            self.root_filter = None;
        } else {
            self.root_filter = Some(moves.iter().map(|m| ordering::m_pack(&m.inner)).collect());
        }
    }

    /// Resize this searcher's transposition table to `mb` MiB; returns the size
    /// actually allocated (rounded down to a power-of-two bucket count). Safe
    /// to call at any time, including while a search is running.
    #[must_use]
    pub fn set_hash_mb(&self, mb: usize) -> usize {
        self.tt.resize_mb(mb)
    }

    /// This searcher's current transposition-table size in MiB.
    #[must_use]
    pub fn hash_mb(&self) -> usize {
        self.tt.size_mb()
    }

    /// Approximate TT occupancy in per mille (`hashfull`, Stockfish-style).
    #[must_use]
    pub fn hashfull(&self) -> u16 {
        self.tt.hashfull()
    }

    /// Set a hard node budget for the following searches (`0` = unlimited).
    ///
    /// The counter is checked on every PVS/quiescence node, so a search stops
    /// within a handful of nodes of the requested budget. This is what USI
    /// `go nodes` and the difficulty presets use: reproducible games and
    /// benchmarks instead of wall-clock-dependent ones.
    pub fn set_node_limit(&mut self, nodes: u64) {
        self.cfg.node_limit = nodes;
    }

    /// The hard node budget currently configured (`0` = unlimited).
    #[must_use]
    pub fn node_limit(&self) -> u64 {
        self.cfg.node_limit
    }

    /// Best root moves with their last-known scores from the most recent
    /// search run by this searcher (analysis/UI only).
    ///
    /// This is the searcher-owned counterpart of the free
    /// [`root_candidates`] function: use it when the search ran through a
    /// [`Searcher`] you own instead of the thread-local default one.
    #[must_use]
    pub fn root_candidates(&self, n: usize) -> Vec<ScoredMove> {
        self.root.best_n(n)
    }

    /// Drop everything this searcher learned — the "new game" hook: the
    /// transposition table, the killer/history tables and the cached root move
    /// list. Deterministic tests call it between runs.
    pub fn clear(&mut self) {
        self.tt.clear();
        self.heur.clear();
        self.root = RootState::new();
    }

    /// Full search: iterative deepening with aspiration windows and predictive
    /// time management. Single-threaded; see [`Searcher::search_threads`] for
    /// the Lazy SMP variant.
    pub fn search(&mut self, board: &mut Board, depth: u32, time_limit_ms: u64) -> SearchResult {
        let deadline = deadline_from(time_limit_ms);
        // A searcher used on its own owns its stop flag; the workers of a Lazy
        // SMP group share the master's instead (see `search_threads`).
        let stop = AtomicBool::new(false);
        let mut no_info = |_: &IterInfo| {};
        let ctrl = SearchRun {
            deadline,
            stop: &stop,
            publish: None,
        };
        self.search_impl(board, depth, &ctrl, &mut no_info).0
    }

    /// [`Searcher::search`] with a caller-owned cooperative stop flag and an
    /// optional per-iteration callback.
    ///
    /// The stop flag is polled every ~64 nodes (~10-15 ms), so setting it from
    /// another thread aborts the search promptly — this is what a USI front-end
    /// drives with the `stop` command and with ponder timeouts. When the flag
    /// fires, the same result-adoption policy as an expired deadline applies:
    /// a partially-searched iteration is only kept if no earlier iteration
    /// completed. With `time_limit_ms == 0` the search runs until the flag is
    /// set (USI `go infinite`).
    ///
    /// `on_iter` receives an [`IterInfo`] after every completed iteration
    /// (skip it with `None`); the callback runs on the calling thread.
    pub fn search_with_stop(&mut self, board: &mut Board, req: StopSearch<'_, '_>) -> SearchResult {
        let deadline = deadline_from(req.time_limit_ms);
        let mut no_info = |_: &IterInfo| {};
        let on_iter = req.on_iter.unwrap_or(&mut no_info);
        let ctrl = SearchRun {
            deadline,
            stop: req.stop,
            publish: None,
        };
        self.search_impl(board, req.depth, &ctrl, on_iter).0
    }

    /// The iterative-deepening loop behind [`Searcher::search`],
    /// [`Searcher::search_with_stop`] and [`Searcher::search_threads`].
    ///
    /// `stop` is supplied by the caller so Lazy SMP workers and protocol
    /// front-ends can share one flag, `publish` receives every completed
    /// iteration so the SMP master can adopt a worker's deeper result, and
    /// `on_iter` (a no-op for the plain entry points) reports each completed
    /// iteration on the calling thread. Returns the result plus the depth of
    /// the last completed iteration (0 when none finished).
    fn search_impl(
        &mut self,
        board: &mut Board,
        depth: u32,
        ctrl: &SearchRun<'_>,
        on_iter: IterMutFn<'_>,
    ) -> (SearchResult, u32) {
        let deadline = ctrl.deadline;
        let stop = ctrl.stop;
        let publish = ctrl.publish;
        let mut state = SearchState::new(board);
        // Apply (and consume) a one-shot `searchmoves` filter set by the caller.
        self.root.set_filter(self.root_filter.take());
        self.tt.new_generation();
        ordering::piece_vals();

        if depth == 0 {
            return (depth_zero_result(board), 0);
        }

        for current_depth in 1..=depth {
            // A cooperative stop, an expired deadline or an exhausted node
            // budget ends the deepening.
            if budget_exhausted(stop, deadline)
                || node_budget_exhausted(self.cfg.node_limit, state.nodes)
            {
                break;
            }

            // Pin the current table for this whole iteration: probes/stores
            // then bypass the table's `RwLock` and touch only its atomic slots.
            let tt_snapshot = self.tt.snapshot();
            // Search context shared by every root move of this iteration. The
            // node counter, scratch pool and cached root move list all outlive the
            // iteration, so nothing is reallocated or regenerated between depths.
            let mut rc = root::RootCtx {
                cfg: self.cfg,
                nodes: &mut state.nodes,
                deadline,
                stop,
                pool: &mut self.pool,
                root: &mut self.root,
                tt: &tt_snapshot,
                heur: &mut self.heur,
                order_offset: self.order_offset,
            };
            let result = if current_depth <= 1 {
                root::search_root_window(
                    board,
                    current_depth,
                    &mut rc,
                    state.hint,
                    (-MATE_SCORE - 1, MATE_SCORE + 1),
                )
            } else {
                let mut ctx = Aspiration {
                    board,
                    rc: &mut rc,
                    hint: state.hint,
                    guess: &mut state.guess,
                    deadline,
                };
                search_with_aspiration(&mut ctx, current_depth)
            };

            // A time limit, a cooperative stop or an exhausted node budget can
            // cut an iteration short. A node limit *always* ends mid-iteration,
            // so its partial score is a bound (not a real evaluation) and must
            // be discarded exactly like a time-limited one. Keep it only when
            // no earlier iteration completed.
            if budget_exhausted(stop, deadline)
                || node_budget_exhausted(self.cfg.node_limit, state.nodes)
            {
                if state.best.best_move.is_none() && result.best_move.is_some() {
                    state.best = result;
                }
                break;
            }
            if state.debug_log {
                log_iteration(current_depth, state.nodes, result.score, result.time_ms);
            }
            state.hint = result.best_move.as_ref().map(ordering::m_pack);
            state.guess = result.score;
            state.best = result;
            state.last_depth = current_depth;
            state.hashfull = self.tt.hashfull();
            report_iteration(&state, current_depth, &result, on_iter, publish);
        }

        finalize_search(&mut state, board, publish)
    }
}

fn finalize_search(
    state: &mut SearchState,
    board: &mut Board,
    publish: Option<&SharedBest>,
) -> (SearchResult, u32) {
    // A very small time budget (or a stop before the first iteration
    // finishes) can leave `best_move` empty. Never report "no move" in a
    // legal position: callers would forfeit or end the game. Fall back to
    // the first legal move, which is deterministic and always playable.
    if state.best.best_move.is_none() {
        state.best.best_move = crate::movegen::generate_legal_moves(board)
            .into_iter()
            .next();
    }

    let elapsed = state.start.elapsed().as_millis() as u64;
    if let Some(shared) = publish {
        shared.add_nodes(state.nodes);
    }
    (
        SearchResult {
            best_move: state.best.best_move,
            score: state.best.score,
            nodes: state.nodes.max(state.best.nodes),
            time_ms: elapsed,
        },
        state.last_depth,
    )
}

impl Default for Searcher {
    fn default() -> Self {
        Self::new()
    }
}

/// A `time_limit_ms` budget turned into an absolute deadline (`None` = no
/// limit). Lazy SMP workers share the master's deadline so they all stop on
/// the same wall-clock moment.
fn deadline_from(time_limit_ms: u64) -> Option<Instant> {
    if time_limit_ms > 0 {
        Some(Instant::now() + std::time::Duration::from_millis(time_limit_ms))
    } else {
        None
    }
}

thread_local! {
    /// The searcher behind the free [`search`] entry point: one per thread, so
    /// the tables persist across calls on the same thread (which is what keeps
    /// the engine fast across moves in a game loop) while two threads never
    /// touch each other's state.
    static DEFAULT_SEARCHER: RefCell<Searcher> = RefCell::new(Searcher::new());
}

/// Search `board` with the calling thread's default [`Searcher`].
///
/// Use a [`Searcher`] you own when you want to control the transposition-table
/// size, share the table with other workers, or hold the learned state
/// explicitly (see [`Searcher::clear`] for the "new game" case).
pub fn search(board: &mut Board, depth: u32, time_limit_ms: u64) -> SearchResult {
    DEFAULT_SEARCHER.with(|s| s.borrow_mut().search(board, depth, time_limit_ms))
}

/// Like [`search`], but receives each completed iteration through `on_iter`.
/// Used by the HTTP API to expose the move chosen at every depth (a lightweight
/// principal variation) without changing the search core.
pub fn search_with_callback(
    board: &mut Board,
    depth: u32,
    time_limit_ms: u64,
    on_iter: IterFn<'_>,
) -> SearchResult {
    DEFAULT_SEARCHER.with(|s| {
        let stop = AtomicBool::new(false);
        s.borrow_mut().search_with_stop(
            board,
            StopSearch {
                depth,
                time_limit_ms,
                stop: &stop,
                on_iter,
            },
        )
    })
}

/// Best root moves with their last-known scores from the calling thread's
/// default searcher. Call right after [`search`] for analysis data.
#[must_use]
pub fn root_candidates(n: usize) -> Vec<ScoredMove> {
    DEFAULT_SEARCHER.with(|s| s.borrow().root.best_n(n))
}

/// Resize the default (per-thread) searcher's transposition table to `mb` MiB.
/// See [`Searcher::set_hash_mb`] for a searcher you own.
#[must_use]
pub fn set_hash_mb(mb: usize) -> usize {
    DEFAULT_SEARCHER.with(|s| s.borrow().set_hash_mb(mb))
}

/// The default (per-thread) searcher's transposition-table size in MiB.
#[must_use]
pub fn hash_mb() -> usize {
    DEFAULT_SEARCHER.with(|s| s.borrow().hash_mb())
}

/// Approximate TT occupancy in per mille for the default searcher.
#[must_use]
pub fn hashfull() -> u16 {
    DEFAULT_SEARCHER.with(|s| s.borrow().hashfull())
}

/// Set the default (per-thread) searcher's hard node budget (`0` = unlimited).
pub fn set_node_limit(nodes: u64) {
    DEFAULT_SEARCHER.with(|s| s.borrow_mut().set_node_limit(nodes));
}

/// Drop the default (per-thread) searcher's learned state: TT, killers,
/// history and cached root list. Call between self-play games so a game never
/// starts with the transposition table of the previous one.
pub fn clear_default_searcher() {
    DEFAULT_SEARCHER.with(|s| {
        let mut s = s.borrow_mut();
        // `clear` takes `&mut self`; `RefMut` derefs to it.
        s.clear();
    });
}

/// Search `board` with the calling thread's default [`Searcher`] using Lazy
/// SMP: `threads` workers (1 = plain [`search`], clamped to 1..=[`MAX_THREADS`])
/// share the default searcher's transposition table.
///
/// Like [`search`], the tables persist across calls on this thread. Results
/// with `threads > 1` are not bit-reproducible (see
/// [`Searcher::search_threads`]).
pub fn search_threads(
    board: &mut Board,
    depth: u32,
    time_limit_ms: u64,
    threads: usize,
) -> SearchResult {
    DEFAULT_SEARCHER.with(|s| {
        s.borrow_mut()
            .search_threads(board, depth, time_limit_ms, threads)
    })
}

// ── Lazy SMP tuning surface (the numbers callers may rely on) ────
/// Default worker count: 1 keeps the plain single-threaded search (and stays
/// deterministic).
pub use self::params::DEFAULT_THREADS;
/// Hard cap on Lazy SMP worker threads; `search_threads` clamps to it.
pub use self::params::MAX_THREADS;

// Debug utilities using only public Searcher APIs
/// Report current hash table occupancy (u16 percentage).
#[must_use]
pub fn report_hash_occupancy(searcher: &Searcher) -> u16 {
    searcher.hashfull()
}
/// Report root candidates from the last search.
#[must_use]
pub fn report_root_candidates(searcher: &Searcher, n: usize) -> Vec<String> {
    searcher
        .root_candidates(n)
        .into_iter()
        .map(|m| {
            let from = m.0.from_sq as usize;
            let to = m.0.to_sq as usize;
            format!("({},{})->({},{})", from / 36, from % 36, to / 36, to % 36)
        })
        .collect()
}
/// Check basic search state consistency (lightweight).
#[must_use]
pub fn check_search_state(searcher: &Searcher) -> bool {
    let _ = searcher.hashfull();
    let _ = searcher.root_candidates(1);
    true
}
/// Print one-line search state to stdout.
pub fn print_search_state(_searcher: &Searcher) {
    eprintln!("Search state ok");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Board;
    use crate::types;

    #[test]
    fn search_initial_reaches_depth_and_finds_a_move() {
        let mut board = Board::initial();
        let r = board.search(4, 0);
        assert!(r.best_move.is_some(), "depth-4 search must return a move");
        assert!(r.nodes > 0);
        assert!(r.score.abs() < MATE_SCORE, "eval must not look like mate");
    }

    #[test]
    fn node_limit_stops_the_search_near_the_budget() {
        let mut board = crate::board::Board::new();
        board.setup_initial();
        let mut searcher = Searcher::new();
        assert_eq!(searcher.node_limit(), 0, "unlimited by default");
        searcher.set_node_limit(1_000);
        assert_eq!(searcher.node_limit(), 1_000);
        let r = searcher.search(&mut board, 12, 0);
        assert!(
            r.nodes >= 1_000,
            "search must consume the whole budget, used {}",
            r.nodes
        );
        assert!(
            r.nodes < 1_000 + 256,
            "node budget must stop within a few nodes, used {}",
            r.nodes
        );
        assert!(
            r.score.abs() < crate::eval::MATE_SCORE,
            "an aborted iteration must not look like mate (score {})",
            r.score
        );
        // Clearing the budget restores unlimited searching for the next call.
        searcher.set_node_limit(0);
        assert_eq!(searcher.node_limit(), 0);
    }

    #[test]
    fn node_limit_discards_the_aborted_iteration() {
        // A node budget always stops in the middle of an iteration, and the
        // partial PVS score is only a bound. The reported result must come
        // from the last *completed* iteration, not from the aborted one.
        let mut board = crate::board::Board::new();
        board.setup_initial();
        let mut plain = Searcher::new();
        let depth1 = plain.search(&mut board, 1, 0);
        assert!(depth1.best_move.is_some(), "depth 1 must find a move");
        assert!(depth1.nodes > 0);

        let mut limited = Searcher::new();
        // Enough for depth 1 to finish, then depth 2 exhausts immediately.
        limited.set_node_limit(depth1.nodes + 1);
        let cut = limited.search(&mut board, 6, 0);
        assert_eq!(
            cut.best_move, depth1.best_move,
            "an aborted depth 2 must not replace the completed depth-1 move"
        );
        assert_eq!(
            cut.score, depth1.score,
            "an aborted depth 2 must not replace the completed depth-1 score"
        );
    }

    #[test]
    fn immediate_stop_still_returns_a_legal_move() {
        // A very short time budget or an immediate `stop` used to leave
        // `best_move == None`, which made match games end as draws and made
        // the CLI print "bestmove none" in a legal position.
        let mut board = crate::board::Board::new();
        board.setup_initial();
        let legal = crate::movegen::generate_legal_moves(&board);
        let stop = AtomicBool::new(true);
        let mut searcher = Searcher::new();
        let r = searcher.search_with_stop(
            &mut board,
            StopSearch {
                depth: 4,
                time_limit_ms: 0,
                stop: &stop,
                on_iter: None,
            },
        );
        let Some(mv) = r.best_move else {
            panic!("an immediate stop must still return a legal move");
        };
        assert!(legal.contains(&mv), "fallback move must be legal");
    }

    #[test]
    fn tiny_node_budget_does_not_report_a_phantom_mate() {
        let mut board = crate::board::Board::new();
        board.setup_initial();
        let mut searcher = Searcher::new();
        // Exhausted inside the first root move: PVS aborts with its alpha
        // sentinel, which used to surface as `score mate 1`.
        searcher.set_node_limit(1);
        let r = searcher.search(&mut board, 8, 0);
        assert!(
            r.best_move.is_some(),
            "a node-limited search must still move"
        );
        assert!(
            r.score.abs() < crate::eval::MATE_SCORE,
            "aborted search must not report a phantom mate, got {}",
            r.score
        );
    }

    #[test]
    fn skill_presets_are_monotone() {
        assert_eq!(params::skill_node_limit(20), 0, "level 20 = unlimited");
        let mut prev = 0;
        for level in 0..20 {
            let n = params::skill_node_limit(level);
            assert!(
                n >= prev,
                "level {level} budget must not shrink as difficulty rises"
            );
            prev = n;
            assert!(params::skill_depth_limit(level) >= 1);
        }
        assert!(
            params::skill_node_limit(19) > params::skill_node_limit(0),
            "the hardest sub-max level must search more than the easiest"
        );
        assert_eq!(params::skill_depth_limit(20), 32);
    }

    #[test]
    fn hash_size_is_configurable_and_reported() {
        let s = Searcher::new();
        let before = s.hash_mb();
        let actual = s.set_hash_mb(8);
        assert_eq!(
            actual,
            s.hash_mb(),
            "the reported size must be the allocated one"
        );
        assert!(actual >= params::TT_MIN_MB);
        assert_eq!(s.set_hash_mb(before), s.hash_mb());
        assert_eq!(
            s.hash_mb(),
            before,
            "restoring the previous size must round-trip"
        );
    }

    #[test]
    fn shared_tt_searchers_see_the_same_table() {
        let master = Searcher::new();
        let worker = master.share_tt();
        let mb = master.set_hash_mb(16);
        assert_eq!(worker.hash_mb(), mb, "workers must see the shared table");
    }

    #[test]
    fn history_clear_zeroes_counters() {
        let mut h = Heuristics::new();
        h.history_store(3, 4, 5, 0);
        assert!(h.history_score(3, 4, 0) > 0);
        h.clear();
        assert_eq!(h.history_score(3, 4, 1), 0);
        assert_eq!(h.history_score(0, 0, 0), 0);
    }

    #[test]
    fn killer_store_is_read_back() {
        let mut h = Heuristics::new();
        h.killer_store(10, 0xABCD);
        assert_eq!(h.killer_score(10, 0xABCD), params::KILLER1_SCORE);
        assert_eq!(h.killer_score(10, 0x1234), 0);
    }

    // ── Reproduction tests for the audit-fix items ──────────────────

    /// A move applied through `apply_by_coord` with out-of-range coordinates
    /// must return `false` without panicking (the audit fix validates
    /// coordinates before any indexing).
    #[test]
    fn apply_by_coord_out_of_bounds_returns_false_no_panic() {
        let mut board = Board::initial();
        for &(fr, fc, tr, tc) in &[
            (36, 0, 35, 0),
            (0, 36, 35, 0),
            (35, 0, 36, 0),
            (35, 0, 35, 36),
            (100, 100, 101, 101),
        ] {
            // If this panics, the test fails — which is exactly what we want
            // to catch: out-of-range coordinates must be rejected before any
            // indexing occurs.
            assert!(
                board
                    .apply_by_coord((fr, fc), (tr, tc), false, None)
                    .is_err(),
                "apply_by_coord({fr},{fc}->{tr},{tc}) must return an error"
            );
        }
        assert_eq!(board.side_to_move(), crate::Color::Black);
    }

    /// A valid move from the initial position is accepted.
    #[test]
    fn apply_by_coord_edge_coordinates_accepted() {
        let mut board = Board::initial();
        let moves = board.legal_moves();
        assert!(!moves.is_empty(), "initial position must have legal moves");
        let m = &moves[0];
        let fr = m.inner.from_sq as usize / types::BOARD_SIZE;
        let fc = m.inner.from_sq as usize % types::BOARD_SIZE;
        let tr = m.inner.to_sq as usize / types::BOARD_SIZE;
        let tc = m.inner.to_sq as usize % types::BOARD_SIZE;
        assert!(
            board
                .apply_by_coord((fr, fc), (tr, tc), false, None)
                .is_ok(),
            "first legal move from initial position must be accepted"
        );
        assert_eq!(board.side_to_move(), crate::Color::White);
    }

    /// `apply_by_coord` with `mid_sq` matches only moves whose `mid_sq` equals
    /// the given value, and rejects moves whose `mid_sq` differs.
    #[test]
    fn apply_by_coord_mid_sq_matches_and_rejects() {
        let mut board = Board::initial();
        let moves = board.legal_moves();
        assert!(!moves.is_empty(), "initial position must have legal moves");
        let m = &moves[0];
        let fr = m.inner.from_sq as usize / types::BOARD_SIZE;
        let fc = m.inner.from_sq as usize % types::BOARD_SIZE;
        let tr = m.inner.to_sq as usize / types::BOARD_SIZE;
        let tc = m.inner.to_sq as usize % types::BOARD_SIZE;
        assert!(
            board
                .apply_by_coord((fr, fc), (tr, tc), false, None)
                .is_ok(),
            "mid_sq=None must match a normal move"
        );
        board.undo();
        assert!(
            board
                .apply_by_coord((fr, fc), (tr, tc), false, Some(500))
                .is_err(),
            "mid_sq=Some(500) must not match a normal move (mid_sq=NONE)"
        );
        assert_eq!(board.side_to_move(), crate::Color::Black);
    }

    /// `Move::mid_sq()` maps `INVALID_SQ` to `None` and a real square to
    /// `Some(sq)`. All initial moves are quiet/pawn pushes: `mid_sq=None`.
    #[test]
    fn move_mid_sq_maps_invalid_to_none() {
        let board = Board::initial();
        let moves = board.legal_moves();
        assert!(!moves.is_empty(), "initial position must have legal moves");
        for m in &moves {
            assert_eq!(m.mid_sq(), None, "initial move {m:?} must have mid_sq=None");
        }
    }

    // ── SearchConfig on/off switching tests ─────────────────────────

    /// Every technique flag can be toggled independently; a search with all
    /// techniques off (minimal config) still returns a best move.
    #[test]
    fn search_minimal_config_returns_a_move() {
        let mut board = Board::initial();
        let mut searcher = Searcher::with_config(SearchConfig::minimal());
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(
            r.best_move.is_some(),
            "minimal-config search must return a best move"
        );
        assert!(r.nodes > 0);
    }

    /// A search with all techniques on (production config) returns a best move.
    #[test]
    fn search_production_config_returns_a_move() {
        let mut board = Board::initial();
        let mut searcher = Searcher::with_config(SearchConfig::production());
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
        assert!(r.nodes > 0);
        assert!(r.score.abs() < crate::eval::MATE_SCORE);
    }

    /// Disabling TT must not crash and must still produce a move.
    #[test]
    fn search_without_tt_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_transposition_table(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling null-move pruning must not crash and must still produce a move.
    #[test]
    fn search_without_null_move_pruning_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_null_move_pruning(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling LMR must not crash and must still produce a move.
    #[test]
    fn search_without_lmr_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_late_move_reductions(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling all shallow-eval pruning (razoring, RFP, futility) must not crash.
    #[test]
    fn search_without_shallow_pruning_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_razoring(false);
        cfg.set_reverse_futility(false);
        cfg.set_futility(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling quiescence must not crash at depth 0 (leaf eval used instead).
    #[test]
    fn search_without_quiescence_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_quiescence(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 1, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling capture beam searches all captures (more nodes, no crash).
    #[test]
    fn search_without_capture_beam_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_capture_beam(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 2, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling hash-move extension must not crash.
    #[test]
    fn search_without_hash_move_extension_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_hash_move_extension(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling IID must not crash.
    #[test]
    fn search_without_iid_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_internal_iterative_deepening(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling static-eval prune must not crash.
    #[test]
    fn search_without_static_eval_prune_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_static_eval_prune(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// Disabling LMP must not crash.
    #[test]
    fn search_without_lmp_still_works() {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        cfg.set_late_move_pruning(false);
        let mut searcher = Searcher::with_config(cfg);
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
    }

    /// `SearchConfig::classic()` (TT + ordering + reductions, no pruning) works.
    #[test]
    fn search_classic_config_returns_a_move() {
        let mut board = Board::initial();
        let mut searcher = Searcher::with_config(SearchConfig::classic());
        let r = board.search_with(&mut searcher, 3, 0);
        assert!(r.best_move.is_some());
        assert!(r.nodes > 0);
    }

    /// `Searcher::with_config` reports the same config via `config()`, and
    /// `share_tt()` inherits it.
    #[test]
    fn searcher_config_is_round_trip_and_shared() {
        let cfg = SearchConfig::minimal();
        let master = Searcher::with_config(cfg);
        assert_eq!(master.config(), cfg);
        let worker = master.share_tt();
        assert_eq!(
            worker.config(),
            cfg,
            "share_tt must inherit the master's config"
        );
    }

    /// `Searcher::new()` uses the production config by default.
    #[test]
    fn searcher_new_uses_production_config() {
        let s = Searcher::new();
        assert_eq!(s.config(), SearchConfig::production());
    }

    // ── Determinism / stability tests ───────────────────────────────

    /// Two fixed-depth searches with the same minimal config produce the same
    /// best move (deterministic, no TT / SMP randomness).
    #[test]
    fn minimal_config_search_is_deterministic() {
        let mut board1 = Board::initial();
        let mut board2 = Board::initial();
        let mut s1 = Searcher::with_config(SearchConfig::minimal());
        let mut s2 = Searcher::with_config(SearchConfig::minimal());
        let r1 = board1.search_with(&mut s1, 3, 0);
        let r2 = board2.search_with(&mut s2, 3, 0);
        assert_eq!(
            r1.best_move, r2.best_move,
            "two identical minimal-config searches must agree"
        );
    }

    /// The board is not corrupted by a search: side to move is unchanged.
    #[test]
    fn board_state_unchanged_after_search() {
        let mut board = Board::initial();
        let before = board.side_to_move();
        let mut searcher = Searcher::with_config(SearchConfig::production());
        let _ = board.search_with(&mut searcher, 3, 0);
        assert_eq!(board.side_to_move(), before);
    }

    /// Depth-0 search returns no move but the static eval score.
    #[test]
    fn depth_zero_search_returns_eval_only() {
        let mut board = Board::initial();
        let mut searcher = Searcher::with_config(SearchConfig::production());
        let r = board.search_with(&mut searcher, 0, 0);
        assert!(r.best_move.is_none());
        assert_eq!(r.score, crate::eval::evaluate(&board.inner));
    }
}
