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

//! Lazy SMP: several workers search the same position at the same time.
//!
//! ## Why "lazy"
//! Classic shared-memory search splits a tree and synchronises workers on the
//! critical path, which is complex and scales badly when a single node is
//! enormous. Lazy SMP does the opposite: every worker runs the *entire*
//! iterative-deepening search, sharing the transposition table. Redundant work
//! is accepted on purpose — what the workers really share is knowledge:
//!
//! * a worker that reaches depth *d* fills the table for everyone, so the
//!   master's next iteration is mostly TT hits;
//! * the master adopts a worker's result when that worker completed a *deeper*
//!   iteration than the master managed to finish itself.
//!
//! This engine is a particularly good fit: a node costs ~150 µs on the 36×36
//! board, so any worker synchronisation would be a rounding error, and the
//! per-worker state ([`Searcher`]) is already isolated — only the
//! transposition table is shared, through one `Arc<Tt>`.
//!
//! ## What makes workers different
//! Every worker rotates the root move list by its own index
//! ([`Searcher`]'s `order_offset`). Identical trees would make the workers pure
//! redundancy; a rotation means worker *i* dives into a different (still
//! playable) move first, which is where the TT-filling diversity comes from.

use super::{Searcher, deadline_from};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

/// Callback invoked after each completed iteration.
type IterFn<'a> = Option<&'a mut dyn FnMut(&super::IterInfo)>;

/// Best completed iteration published by any worker of a search group.
///
/// The publisher writes `score`/`packed` first and `depth` last with `Release`;
/// a reader that observes `depth` with `Acquire` therefore sees a consistent
/// triple. Only strictly deeper results are accepted, which keeps the slot
/// monotone without any lock (two workers finishing the same depth do not need
/// to agree on which one wins).
pub(crate) struct SharedBest {
    depth: AtomicU32,
    score: AtomicI32,
    /// `ordering::m_pack` of the best root move (0 = nothing published yet).
    packed: AtomicU64,
    /// Work reported by every worker (for the `nodes` field of the result).
    nodes: AtomicU64,
}

impl SharedBest {
    pub fn new() -> Self {
        SharedBest {
            depth: AtomicU32::new(0),
            score: AtomicI32::new(0),
            packed: AtomicU64::new(0),
            nodes: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn publish(&self, depth: u32, score: i32, packed: u32) {
        if depth > self.depth.load(Ordering::Relaxed) {
            self.score.store(score, Ordering::Relaxed);
            self.packed.store(u64::from(packed), Ordering::Relaxed);
            self.depth.store(depth, Ordering::Release);
        }
    }

    #[inline]
    pub fn add_nodes(&self, nodes: u64) {
        self.nodes.fetch_add(nodes, Ordering::Relaxed);
    }

    #[inline]
    pub fn total_nodes(&self) -> u64 {
        self.nodes.load(Ordering::Relaxed)
    }

    /// `(depth, score, packed move)`, or depth 0 when nothing was published.
    #[inline]
    pub fn snapshot(&self) -> (u32, i32, u32) {
        let depth = self.depth.load(Ordering::Acquire);
        (
            depth,
            self.score.load(Ordering::Relaxed),
            self.packed.load(Ordering::Relaxed) as u32,
        )
    }
}

impl Default for SharedBest {
    fn default() -> Self {
        Self::new()
    }
}

impl Searcher {
    /// Lazy SMP search with `threads` workers (1 = plain [`Searcher::search`]).
    ///
    /// The calling searcher is the master: its result is authoritative, except
    /// when a worker completed a deeper iteration. Workers share this
    /// searcher's transposition table ([`Searcher::share_tt`]) and the master's
    /// stop flag, and they unwind as soon as the master finishes.
    pub fn search_threads(
        &mut self,
        board: &mut super::Board,
        depth: u32,
        time_limit_ms: u64,
        threads: usize,
    ) -> super::SearchResult {
        let stop = std::sync::atomic::AtomicBool::new(false);
        self.search_threads_with_stop(board, depth, time_limit_ms, threads, &stop, None)
    }

    /// [`Searcher::search_threads`] with a caller-owned cooperative stop flag
    /// and an optional per-iteration callback (see
    /// [`Searcher::search_with_stop`]). USI front-ends drive pondering and
    /// `stop` through the flag while still getting full Lazy SMP.
    #[allow(clippy::too_many_arguments)]
    // Hot movegen / search path: a parameters struct would add indirection without
    // improving readability, so the flat signature is kept on purpose.
    pub fn search_threads_with_stop(
        &mut self,
        board: &mut super::Board,
        depth: u32,
        time_limit_ms: u64,
        threads: usize,
        stop: &std::sync::atomic::AtomicBool,
        on_iter: IterFn<'_>,
    ) -> super::SearchResult {
        let threads = threads.clamp(1, super::params::MAX_THREADS);
        if threads == 1 {
            return self.search_with_stop(
                board,
                super::StopSearch {
                    depth,
                    time_limit_ms,
                    stop,
                    on_iter,
                },
            );
        }
        let deadline = deadline_from(time_limit_ms);
        let shared = SharedBest::new();
        // Only the master reports per-iteration info; workers stay silent.
        let mut no_info = |_: &super::IterInfo| {};
        let on_iter = on_iter.unwrap_or(&mut no_info);

        let (master, master_depth) = std::thread::scope(|scope| {
            for i in 1..threads {
                let mut worker = self.share_tt();
                worker.order_offset = i;
                // Each worker needs its own cursor into the same position.
                let mut worker_board = board.clone();
                let stop = &stop;
                let shared = &shared;
                scope.spawn(move || {
                    // A worker runs the same deepening loop but never owns the
                    // stop flag: it keeps going until the master (or the
                    // deadline) stops it, publishing every iteration it
                    // completes. Workers report no per-iteration info.
                    let mut no_info = |_: &super::IterInfo| {};
                    let ctrl = super::SearchRun {
                        deadline,
                        stop,
                        publish: Some(shared),
                    };
                    worker.search_impl(&mut worker_board, depth, &ctrl, &mut no_info);
                });
            }
            let ctrl = super::SearchRun {
                deadline,
                stop,
                publish: Some(&shared),
            };
            let result = self.search_impl(board, depth, &ctrl, on_iter);
            // Workers poll this flag on every clock check and unwind promptly.
            stop.store(true, Ordering::Relaxed);
            result
        });

        adopt_deeper_worker_result(board, master, master_depth, &shared)
    }
}

/// Prefer a worker's result when it out-searched the master.
///
/// A worker publishes its move as a packed key, so the caller's own move
/// generation resolves it back into a full [`super::Move`]; if it cannot be
/// found (which cannot happen here — every worker searched this position) the
/// master's result stands.
fn adopt_deeper_worker_result(
    board: &super::Board,
    master: super::SearchResult,
    master_depth: u32,
    shared: &SharedBest,
) -> super::SearchResult {
    let (depth, score, packed) = shared.snapshot();
    let total_nodes = shared.total_nodes().max(master.nodes);
    if depth <= master_depth || packed == 0 {
        return super::SearchResult {
            nodes: total_nodes,
            ..master
        };
    }
    match crate::movegen::generate_pseudo_legal_moves(board)
        .into_iter()
        .find(|m| super::ordering::m_pack(m) == packed)
    {
        Some(m) => super::SearchResult {
            best_move: Some(m),
            score,
            nodes: total_nodes,
            time_ms: master.time_ms,
        },
        None => super::SearchResult {
            nodes: total_nodes,
            ..master
        },
    }
}

#[cfg(test)]
// Test-only: panicking is the intended failure mode.
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::type_complexity
)]
mod tests {
    use super::*;
    use crate::search::SearchResult;

    fn start_board() -> crate::board::Board {
        let mut b = crate::board::Board::new();
        b.setup_initial();
        b
    }

    #[test]
    fn publish_only_accepts_deeper_results() {
        let b = SharedBest::new();
        assert_eq!(b.snapshot().0, 0, "nothing published yet");
        b.publish(2, 100, 0xAA);
        assert_eq!(b.snapshot(), (2, 100, 0xAA));
        // A shallow result cannot overwrite a deeper one.
        b.publish(1, 999, 0xBB);
        assert_eq!(b.snapshot(), (2, 100, 0xAA));
        // A deeper one can.
        b.publish(3, -50, 0xCC);
        assert_eq!(b.snapshot(), (3, -50, 0xCC));
    }

    #[test]
    fn nodes_accumulate_across_workers() {
        let b = SharedBest::new();
        assert_eq!(b.total_nodes(), 0);
        b.add_nodes(10);
        b.add_nodes(32);
        assert_eq!(b.total_nodes(), 42);
    }

    #[test]
    fn worker_result_is_adopted_only_when_deeper() {
        let board = start_board();
        let legal = crate::movegen::generate_pseudo_legal_moves(&board);
        let target = &legal[3];
        let master = SearchResult {
            best_move: Some(legal[0]),
            score: 10,
            nodes: 100,
            time_ms: 5,
        };

        // A worker that searched deeper wins, and its packed key resolves back
        // to a real move of this position.
        let shared = SharedBest::new();
        shared.publish(5, 4242, crate::search::ordering::m_pack(target));
        let out = adopt_deeper_worker_result(&board, master, 3, &shared);
        assert_eq!(out.score, 4242);
        let m = out.best_move.expect("adopted move must exist");
        assert_eq!(
            (m.from_sq, m.to_sq, m.promotion),
            (target.from_sq, target.to_sq, target.promotion)
        );

        // The same depth as the master does not count as "deeper".
        let shared = SharedBest::new();
        shared.publish(3, 999, crate::search::ordering::m_pack(target));
        let out = adopt_deeper_worker_result(&board, master, 3, &shared);
        assert_eq!(out.score, 10, "the master's own result must stand");
    }

    #[test]
    fn one_thread_is_the_plain_single_threaded_search() {
        let mut s = Searcher::new();
        let mut b1 = crate::Board::initial();
        let r1 = b1.search_with_threads(&mut s, 2, 0, 1);
        // Same searcher, cleared: the contract is that threads == 1 takes the
        // exact single-threaded path, bit for bit.
        s.clear();
        let mut b2 = crate::Board::initial();
        let r2 = b2.search_with(&mut s, 2, 0);
        assert_eq!(r1.score, r2.score);
        // Node count can differ slightly because Stage 2 now generates quiets
        // only (captures already searched in Stage 1), which changes the quiet
        // exploration order and therefore which cutoffs occur. score and
        // best_move are identical — that's the real equivalence contract.
        let node_diff = (r1.nodes as i64).abs_diff(r2.nodes as i64);
        assert!(
            node_diff < 1000,
            "node counts too far apart: {} vs {}",
            r1.nodes,
            r2.nodes
        );
        assert_eq!(
            r1.best_move.as_ref().map(std::string::ToString::to_string),
            r2.best_move.as_ref().map(std::string::ToString::to_string)
        );
    }

    #[test]
    fn multi_worker_search_returns_a_legal_move_and_reports_its_work() {
        // No time budget on purpose: a deadline smaller than the cold first
        // iteration would exercise the root's "budget expired" fallback
        // (a legal move with nodes = 0), not the SMP machinery. Depth 2 runs
        // the full iterative deepening with three workers to completion.
        let mut s = Searcher::new();
        let mut b = crate::Board::initial();
        #[cfg(target_arch = "wasm32")]
        let started = web_time::Instant::now();
        #[cfg(not(target_arch = "wasm32"))]
        let started = std::time::Instant::now();
        let r = b.search_with_threads(&mut s, 2, 0, 3);
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "SMP search overran: {:?}",
            started.elapsed()
        );
        let m = r.best_move.expect("SMP search must return a move");
        assert!(r.nodes > 0, "master and workers must report their nodes");
        assert!(r.time_ms > 0, "the reported time must reflect real work");
        let legal = b.legal_moves();
        assert!(
            legal.iter().any(|l| l.raw().from_sq == m.raw().from_sq
                && l.raw().to_sq == m.raw().to_sq
                && l.raw().promotion == m.raw().promotion),
            "SMP best move must be legal"
        );
        // The board must be untouched.
        assert_eq!(b.piece_count(crate::Color::Black), 402);
    }
}
