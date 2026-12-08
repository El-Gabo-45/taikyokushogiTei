use super::Options;
use super::parse::{move_name, parse_move, sq_name};
use std::fmt::Write as _;
use taikyokushogi::search::Searcher;
use taikyokushogi::search::params::SearchConfig;
use taikyokushogi::{Board, Color};
pub(super) fn debug_position(board: &Board) {
    let legal = board.legal_moves();
    let captures = legal.iter().filter(|m| m.raw().captured_piece != 0).count();
    let promotions = legal.iter().filter(|m| m.is_promotion()).count();
    let igui = legal.iter().filter(|m| m.is_igui()).count();
    let range_captures = legal.iter().filter(|m| m.raw().range_cap).count();

    println!("=== position diagnostics ===");
    println!("side to move:       {}", board.side_to_move());
    println!("move number:        {}", board.move_number());
    println!(
        "pieces:             black {} / white {}",
        board.piece_count(Color::Black),
        board.piece_count(Color::White)
    );
    println!(
        "legal moves:        {} (captures {}, promotions {}, igui {}, range {})",
        legal.len(),
        captures,
        promotions,
        igui,
        range_captures
    );
    println!("material (B-W):     {}", board.material_score());
    println!("evaluation (STM):   {}", board.evaluate());
    println!(
        "repetition:         {} / {}",
        board.repetition_count(),
        Board::repetition_limit()
    );
    println!("no-progress plies:  {}", board.no_progress_plies());
    println!(
        "game result:        {}",
        board
            .game_result()
            .map_or_else(|| "ongoing".to_string(), |result| result.to_string())
    );
    println!(
        "evaluation backend: {}",
        if board.network().is_some() {
            "NNUE"
        } else {
            "hand-crafted"
        }
    );
    println!("TSFEN:              {}", board.to_tsfen());
}

/// Analyze one legal move by inspecting its effects and searching the
/// resulting position from the opponent's perspective.
pub(super) fn debug_move(board: &Board, token: &str, depth: u32, opt: &Options) {
    let mv = match parse_move(board, token) {
        Ok(mv) => mv,
        Err(error) => {
            println!("error: {error}");
            return;
        }
    };
    let raw = mv.raw();
    let from = mv.from();
    let to = mv.to();
    let moving_piece = board
        .get(from.row, from.col)
        .map_or_else(|| "-".to_string(), |piece| piece.to_string());
    let mut after = board.clone();
    if let Err(error) = after.apply_legal(&mv) {
        println!("error: could not apply `{}`: {error}", move_name(&mv));
        return;
    }

    let active_before = board.evaluate();
    let active_after = -after.evaluate();
    let mut classic_before = board.clone();
    classic_before.set_network(None);
    let mut classic_after = after.clone();
    classic_after.set_network(None);

    println!("=== move diagnostics: {} ===", move_name(&mv));
    println!("moving piece:       {moving_piece}");
    println!(
        "from / to:          {} -> {}",
        sq_name(from.row, from.col),
        sq_name(to.row, to.col)
    );
    println!("promotion:          {}", mv.is_promotion());
    println!("landing capture:    {}", mv.captured().unwrap_or("-"));
    println!("igui:               {}", mv.is_igui());
    println!(
        "range capture:      {} (intermediate value {})",
        raw.range_cap, raw.caps_value
    );
    if raw.mid_piece != 0 {
        println!(
            "mid capture:        {} at {}",
            taikyokushogi::piece_info_by_id(raw.mid_piece).abbrev,
            sq_name(raw.mid_sq as usize / 36, raw.mid_sq as usize % 36)
        );
    }
    println!(
        "active eval:        before {active_before:+}  after {active_after:+} (mover perspective)"
    );
    println!(
        "hand-crafted eval:  before {:+}  after {:+} (mover perspective)",
        classic_before.evaluate(),
        -classic_after.evaluate()
    );
    println!(
        "result after move:  {}",
        after
            .game_result()
            .map_or_else(|| "ongoing".to_string(), |result| result.to_string())
    );
    println!("opponent replies:   {}", after.legal_moves().len());

    if after.game_result().is_some() {
        return;
    }
    let search_depth = depth.saturating_sub(1);
    if search_depth == 0 {
        println!("reply search:       skipped (depth 1 only evaluates the resulting position)");
        return;
    }

    let mut searcher = Searcher::with_config(opt.cfg);
    let _ = searcher.set_hash_mb(opt.hash_mb);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let result = after.search_with_info(
        &mut searcher,
        1,
        taikyokushogi::search::StopSearch {
            depth: search_depth,
            time_limit_ms: opt.movetime,
            stop: &stop,
            on_iter: None,
        },
    );
    println!(
        "reply search:       depth {search_depth}  score {:+} for mover  nodes {}  {}ms",
        -result.score, result.nodes, result.time_ms
    );
    println!(
        "best reply:         {}",
        result
            .best_move
            .as_ref()
            .map_or_else(|| "-".to_string(), move_name)
    );
    for (index, (reply, score)) in taikyokushogi::searcher_root_candidates(&searcher, 5)
        .iter()
        .enumerate()
    {
        println!("  {:>2}. {} {:+}", index + 1, move_name(reply), score);
    }
}

/// `debug eval` — evaluation breakdown: the active backend plus a full
/// hand-crafted decomposition (material / family / zones / king safety /
/// per-piece), cross-checked against the engine's own score.
pub(super) fn debug_eval(board: &Board) {
    let stm_black = board.side_to_move() == Color::Black;
    println!(
        "=== evaluation breakdown (side to move: {}) ===",
        if stm_black { "black" } else { "white" }
    );
    let over = board.game_result().is_some();
    // Hand-crafted score of THIS position (a fresh board has no network).
    let classic = Board::from_tsfen(&board.to_tsfen())
        .unwrap_or_else(|e| panic!("round-trip tsfen failed: {e}"));
    let hand = classic.evaluate();
    match board.network() {
        Some(net) => {
            let mut with_net = Board::from_tsfen(&board.to_tsfen())
                .unwrap_or_else(|e| panic!("round-trip tsfen failed: {e}"));
            with_net.set_network(Some(net.clone()));
            println!(
                "nnue eval:         {}   (attached network; `debug nnue` for the breakdown)",
                with_net.evaluate()
            );
        }
        None => println!("backend:           hand-crafted (attach with `setoption net <path>`)"),
    }
    println!(
        "hand-crafted eval: {}{}",
        hand,
        if over {
            "  (position is over: mate/draw score)"
        } else {
            ""
        }
    );

    println!("--- hand-crafted breakdown (black perspective) ---");
    println!(
        "{}",
        taikyokushogi::debugging::eval_debug::heuristic_debug::format_heuristic_debug(board)
    );
    if over {
        println!("cross-check: skipped (terminal position scores mate/draw, not the heuristic)");
        return;
    }
    let report = taikyokushogi::debugging::eval_debug::heuristic_debug::debug_heuristic(board);
    let expected = if stm_black {
        report.total
    } else {
        -report.total
    };
    if hand == expected {
        println!(
            "cross-check: hand-crafted eval == material/family/zones/king-safety decomposition ({hand}) ✓"
        );
    } else {
        println!(
            "cross-check: MISMATCH hand-crafted {hand} != decomposition {expected} — investigate psqt/zone updates"
        );
    }
}

/// `debug nnue` — Stockfish-style forward-pass report for the current
/// position: bucket, accumulator statistics, PSQT and dense terms, and the
/// incremental-vs-refresh parity check.
pub(super) fn debug_nnue(board: &Board) {
    let Some(net) = board.network().cloned() else {
        println!("error: no NNUE network attached to this position");
        println!(
            "       load one first: `setoption net <path>` (then `position`/`new` re-attach it)"
        );
        return;
    };
    let Some(x) = taikyokushogi::nnue::explain(board) else {
        println!("error: no NNUE state on the board");
        return;
    };
    println!(
        "=== NNUE forward pass (arch {}, {} classes) ===",
        hex16(net.arch_hash()),
        net.num_classes()
    );
    println!(
        "side to move: {}",
        if x.side_to_move == 0 {
            "black"
        } else {
            "white"
        }
    );
    println!(
        "pieces:       black {} + white {} = {}   bucket {}/{}",
        x.pieces[0],
        x.pieces[1],
        x.features,
        x.bucket,
        taikyokushogi::nnue::OUT_BUCKETS
    );
    for (p, s) in x.acc.iter().enumerate() {
        let tag = if p == x.side_to_move as usize {
            "stm "
        } else {
            "nstm"
        };
        println!(
            "acc[{}] min {:+7}  max {:+7}  mean {:+9.1}  clipped {}@0 {}@127",
            tag, s.min, s.max, s.mean, s.clipped_lo, s.clipped_hi
        );
    }
    println!(
        "psqt:         stm {:+}  nstm {:+}  term (diff/2) {:+}",
        x.psqt[x.side_to_move as usize],
        x.psqt[(x.side_to_move as usize) ^ 1],
        x.psqt_term
    );
    println!("dense out:    {:+}", x.dense_out);
    println!(
        "raw:          ({psqt:+} + {dense:+}) / {} = {raw:+}",
        taikyokushogi::nnue::FV_SCALE,
        psqt = x.psqt_term,
        dense = x.dense_out,
        raw = x.raw_total
    );
    println!("eval:         {}", x.eval);
    if x.refresh_eval == x.eval {
        println!("parity:       incremental == full refresh ({}) ✓", x.eval);
    } else {
        println!(
            "parity:       MISMATCH incremental {} != refresh {} — apply/undo bookkeeping bug",
            x.eval, x.refresh_eval
        );
    }
    let classic = Board::from_tsfen(&board.to_tsfen())
        .unwrap_or_else(|e| panic!("round-trip tsfen failed: {e}"));
    println!(
        "classic:      {} (hand-crafted, for reference{})",
        classic.evaluate(),
        if board.game_result().is_some() {
            "; position is over — mate/draw scores apply"
        } else {
            ""
        }
    );
}

/// `debug search [depth]` — deepening trace: one line per completed
/// iteration, then the final result.
pub(super) fn debug_search(board: &mut Board, depth: u32, opt: &mut Options) {
    let config = if opt.cfg == SearchConfig::production() {
        "production"
    } else if opt.cfg == SearchConfig::minimal() {
        "minimal"
    } else if opt.cfg == SearchConfig::classic() {
        "classic"
    } else {
        "custom"
    };
    println!(
        "=== deepening trace (depth ≤ {}, movetime {}ms, {} threads, config: {}) ===",
        depth, opt.movetime, opt.threads, config
    );
    opt.sync_network(board);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let result = board.search_with_info(
        &mut opt.searcher,
        opt.threads,
        taikyokushogi::search::StopSearch {
            depth,
            time_limit_ms: opt.movetime,
            stop: &stop,
            on_iter: Some(&mut |it: &taikyokushogi::search::IterInfo| {
                println!(
                    "depth {:>2}  score {:+7}  nodes {:>10}  time {:>6}ms  hashfull {:>4}  best {}",
                    it.depth,
                    it.score,
                    it.nodes,
                    it.time_ms,
                    it.hashfull,
                    it.best_move.as_ref().map_or_else(|| "-".into(), move_name)
                );
            }),
        },
    );
    println!(
        "best: {}  score {:+}  nodes {}  {}ms",
        result
            .best_move
            .as_ref()
            .map_or_else(|| "-".into(), move_name),
        result.score,
        result.nodes,
        result.time_ms
    );
    for (index, (mv, score)) in taikyokushogi::searcher_root_candidates(&opt.searcher, 5)
        .iter()
        .enumerate()
    {
        println!("  {:>2}. {} {:+}", index + 1, move_name(mv), score);
    }
}

/// Fixed-width hex prefix used by the network arch hash report.
pub(super) fn hex16(hash: &[u8; 32]) -> String {
    let mut s = String::with_capacity(16);
    for b in &hash[..8] {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// `bench search [depth]` — Stockfish-style deterministic bench: fixed
/// positions, fixed depth, single-threaded, untimed. Node counts and the
/// final `bench hash` are bit-reproducible, so diffing that one line
/// across commits catches accidental functional changes. The regression
/// golden lives in [`taikyokushogi::bench`] and is checked by CI.
pub(super) fn bench_search(max_depth: u32) {
    taikyokushogi::bench::run_with(max_depth, |line| println!("{line}"));
}

pub(super) fn status(board: &Board, opt: &Options) {
    let stm = board.side_to_move();
    println!("side to move: {stm}");
    println!("move number:  {}", board.move_number());
    println!("no-progress:  {} / 1000 plies", board.no_progress_plies());
    println!("material:     {} (black-white)", board.material_score());
    println!("legal moves:  {}", board.legal_moves().len());
    println!("eval:         {}", board.evaluate());
    println!(
        "result:       {}",
        board
            .game_result()
            .map_or("ongoing".to_string(), |r| r.to_string())
    );
    println!(
        "engine:       depth {} movetime {}ms threads {} net {} hash {}MiB ({}‰ full) plays {:?}",
        opt.depth,
        opt.movetime,
        opt.threads,
        opt.net_path.as_deref().unwrap_or("hand-crafted"),
        opt.searcher.hash_mb(),
        opt.searcher.hashfull(),
        opt.engine_side
    );
    println!("tsfen:        {}", board.to_tsfen());
}

/// Print stable, copy-pasteable runtime facts for bug reports and QA.
pub(super) fn debug_runtime() {
    println!("version:       {}", taikyokushogi::VERSION);
    println!(
        "build:         {}",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!(
        "target:        {}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    );
    println!("simd_backend:  {}", taikyokushogi::nnue::simd_backend());
    println!(
        "compiled_features: sse3={} sse4.2={} popcnt={} bmi1={} bmi2={} fma={} aes={} sha={} neon={} sve={} sve2={} sme={} avx={} avx2={} avx512f={}",
        cfg!(target_feature = "sse3"),
        cfg!(target_feature = "sse4.2"),
        cfg!(target_feature = "popcnt"),
        cfg!(target_feature = "bmi1"),
        cfg!(target_feature = "bmi2"),
        cfg!(target_feature = "fma"),
        cfg!(target_feature = "aes"),
        cfg!(target_feature = "sha"),
        cfg!(target_feature = "neon"),
        cfg!(target_feature = "sve"),
        cfg!(target_feature = "sve2"),
        cfg!(target_feature = "sme"),
        cfg!(target_feature = "avx"),
        cfg!(target_feature = "avx2"),
        cfg!(target_feature = "avx512f")
    );
    #[cfg(target_arch = "x86_64")]
    println!(
        "cpu_features:  sse3={} sse4.2={} popcnt={} bmi1={} bmi2={} fma={} aes={} sha={} crc32={} avx={} avx2={} avx512f={}",
        std::is_x86_feature_detected!("sse3"),
        std::is_x86_feature_detected!("sse4.2"),
        std::is_x86_feature_detected!("popcnt"),
        std::is_x86_feature_detected!("bmi1"),
        std::is_x86_feature_detected!("bmi2"),
        std::is_x86_feature_detected!("fma"),
        std::is_x86_feature_detected!("aes"),
        std::is_x86_feature_detected!("sha"),
        std::is_x86_feature_detected!("sse4.2"),
        std::is_x86_feature_detected!("avx"),
        std::is_x86_feature_detected!("avx2"),
        std::is_x86_feature_detected!("avx512f")
    );
}
