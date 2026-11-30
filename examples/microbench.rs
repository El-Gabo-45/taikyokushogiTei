// Benchmarks/tools: panic-on-failure is intentional for a diagnostic.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_lossless,
    clippy::unreadable_literal,
    clippy::many_single_char_names,
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::type_complexity,
    clippy::format_push_string,
    clippy::items_after_statements,
    clippy::doc_markdown,
    clippy::needless_borrow,
    clippy::redundant_closure,
    clippy::similar_names,
    clippy::must_use_candidate,
    clippy::map_unwrap_or,
    clippy::unnecessary_cast
)]

use std::time::Instant;
use taikyokushogi::{Board, nnue};

/// Fastest of `runs` timings, in microseconds per call, after a warm-up.
///
/// The warm-up matters: `evaluate` lazily builds the king-safety threat-zone
/// table on first use, so timing the first call would fold ~1 ms of one-off
/// setup into the per-call average.
fn bench<F: FnMut()>(runs: usize, iters: u32, mut f: F) -> f64 {
    for _ in 0..64 {
        f();
    }
    let mut best = f64::INFINITY;
    for _ in 0..runs {
        let t = Instant::now();
        for _ in 0..iters {
            f();
        }
        let us = t.elapsed().as_secs_f64() * 1e6 / f64::from(iters);
        best = best.min(us);
    }
    best
}

fn main() {
    println!("simd backend: {}", nnue::simd_backend());
    let b0 = Board::initial();
    let moves = b0.legal_moves();
    println!("legal moves from start: {}", moves.len());
    println!(
        "legal_moves: {:.2} us/call",
        bench(5, 50, || {
            let _ = b0.legal_moves();
        })
    );
    println!(
        "evaluate: {:.3} us/call",
        bench(5, 500, || {
            let _ = b0.evaluate();
        })
    );
    let m = moves[0];
    let mut b = Board::initial();
    println!(
        "apply+undo: {:.3} us/call",
        bench(5, 500, || {
            b.apply(&m);
            b.undo();
        })
    );
    println!(
        "material_score: {:.3} us/call",
        bench(5, 500, || {
            let _ = b0.material_score();
        })
    );
    println!(
        "clone: {:.3} us/call",
        bench(5, 200, || {
            let _ = b0.clone();
        })
    );
}
