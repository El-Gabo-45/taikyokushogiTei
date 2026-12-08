//! Deterministic search signature ("bench") shared by the CLI and CI.
//!
//! `bench search [depth]` runs a fixed set of positions (see
//! [`crate::bench_data::BENCH_POSITIONS`]) at every depth from 1 to `depth`,
//! single-threaded and untimed, and folds the node counts, scores and best
//! moves into one FNV-1a hash. Node counts and the hash are bit-reproducible
//! across machines, so a change in that one line always means a functional
//! engine change — the cheap regression gate a strength test cannot give you.
//!
//! The expected value for the CI depth is stored in [`GOLDEN_HASH`] and
//! checked by the `bench_signature_is_stable` unit test.

use crate::Board;
use crate::bench_data::BENCH_POSITIONS;
use crate::search::Searcher;
use crate::search::params::SearchConfig;

/// Depth the CI/unit test uses: fast enough for debug builds, deep enough to
/// touch every pruning and ordering stage.
pub const GOLDEN_DEPTH: u32 = 2;

/// Expected [`BenchReport::hash`] at [`GOLDEN_DEPTH`].
pub const GOLDEN_HASH: u64 = 0x24b5_8e14_e217_469b;

/// Expected hash at depth 4, the default of `bench search` (slower; useful
/// when a change only shows up in deeper search).
pub const GOLDEN_HASH_DEPTH4: u64 = 0x677a_f356_3ee5_02b3;

/// Result of one deterministic bench run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchReport {
    /// Maximum depth searched (depths 1..=`depth` per position).
    pub depth: u32,
    pub positions: usize,
    pub total_nodes: u64,
    pub hash: u64,
    pub elapsed_ms: u64,
}

/// FNV-1a, character by character (deterministic across platforms).
fn fnv1a(h: &mut u64, data: &str) {
    for b in data.as_bytes() {
        *h ^= u64::from(*b);
        *h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    *h ^= 0x1D;
}

/// Run the deterministic bench without printing. Prefer [`run_with`] when the
/// caller wants the per-position trace.
#[must_use]
pub fn run_quiet(max_depth: u32) -> BenchReport {
    run_with(max_depth, |_| {})
}

/// Run the deterministic bench and emit one human-readable line per
/// position/depth plus the final summary and hash.
///
/// A position that fails to parse emits an error line and is skipped; the
/// hash then covers the positions that did run, which keeps the function
/// total (the CLI has always behaved this way).
pub fn run_with(max_depth: u32, mut emit: impl FnMut(&str)) -> BenchReport {
    let max_depth = max_depth.max(1);
    let mut searcher = Searcher::with_config(SearchConfig::production());
    // The bench must stay independent from whatever the caller configured on
    // a shared searcher: no node budget, one thread.
    searcher.set_node_limit(0);
    let mut hash = 0x9E37_79B9_7F4A_7C15u64;
    let mut total_nodes = 0u64;
    let mut positions = 0usize;
    let t0 = std::time::Instant::now();
    for (i, tsfen) in BENCH_POSITIONS.iter().enumerate() {
        let mut board = match Board::from_tsfen(tsfen) {
            Ok(b) => b,
            Err(e) => {
                emit(&format!("error: bench position {} is invalid: {e}", i + 1));
                continue;
            }
        };
        positions += 1;
        for depth in 1..=max_depth {
            let r = board.search_with(&mut searcher, depth, 0);
            total_nodes += r.nodes;
            let bm = r
                .best_move
                .as_ref()
                .map(std::string::ToString::to_string)
                .unwrap_or_default();
            emit(&format!(
                "pos {} d{}  nodes {:>10}  score {:+7}  best {}",
                i + 1,
                depth,
                r.nodes,
                r.score,
                bm
            ));
            let d = depth.to_string();
            let sc = r.score.to_string();
            let nd = r.nodes.to_string();
            for part in [*tsfen, d.as_str(), sc.as_str(), bm.as_str(), nd.as_str()] {
                fnv1a(&mut hash, part);
            }
        }
    }
    let elapsed_ms = t0.elapsed().as_millis() as u64;
    emit("───────────────────────────────");
    emit(&format!(
        "{} positions x depths 1..={}   nodes {}   {:.1}s",
        positions,
        max_depth,
        total_nodes,
        elapsed_ms as f64 / 1000.0
    ));
    emit(&format!(
        "bench hash {hash:016x}   (diff this line across commits: changes == functional change)"
    ));
    BenchReport {
        depth: max_depth,
        positions,
        total_nodes,
        hash,
        elapsed_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_signature_is_stable() {
        let r = run_quiet(GOLDEN_DEPTH);
        assert_eq!(
            r.hash, GOLDEN_HASH,
            "search behaviour changed (bench hash {:016x} != golden {:016x}); if intentional, \
             update GOLDEN_HASH and GOLDEN_HASH_DEPTH4 in src/bench.rs",
            r.hash, GOLDEN_HASH
        );
        assert_eq!(r.positions, BENCH_POSITIONS.len());
        assert!(r.total_nodes > 0);
    }

    #[test]
    fn fnv_is_deterministic_and_order_sensitive() {
        let mut a = 0u64;
        let mut b = 0u64;
        for part in ["abc", "def"] {
            fnv1a(&mut a, part);
        }
        for part in ["def", "abc"] {
            fnv1a(&mut b, part);
        }
        assert_ne!(a, b);
        let mut c = 0u64;
        for part in ["abc", "def"] {
            fnv1a(&mut c, part);
        }
        assert_eq!(a, c);
    }
}
