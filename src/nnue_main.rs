#![allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::type_complexity,
    clippy::items_after_statements,
    clippy::doc_markdown,
    clippy::format_push_string
)]
#![allow(clippy::all)]
//! `nnue` — maintenance tool for the NNUE architecture and network files.
//!
//! ```text
//! nnue classes                              print the piece-class table
//! nnue gen-classes [--arch F] [--thresholds a,b,c,d,e,f,g]
//!                                           regenerate rules/nnue_arch.json
//! nnue info <net>                           header, dimensions, hash
//! nnue verify <net>                         load + incremental==refresh check
//! nnue random-net <out> [--seed N]          deterministic random network (tests)
//! nnue dump-positions --net F [--n N] [--seed S] [--thin] [--out F]
//!                                           JSONL for training/parity_gate.py
//!                                           (--thin removes random pieces so every
//!                                           output bucket is exercised)
//! nnue explain <net> [--tsfen FEN] [--plies N] [--seed S]
//!                                           Stockfish-style breakdown of one
//!                                           evaluation (bucket, accumulator
//!                                           stats, PSQT term, dense output,
//!                                           incremental==refresh parity)
//! nnue bench [<net>]                        evals/s, apply+undo overhead
//!
//! Research toolkit (see src/research/mod.rs):
//! nnue multipv [<tsfen>] [--net F] [--depth D] [--n N] [--max-root R] [--time-ms T]
//!                                           best N candidate moves compared
//!                                           (static prefilter + per-line search)
//! nnue tree [<tsfen>] [--net F] [--depth D] [--branching B] [--max-nodes N] [--out F]
//!                                           bounded static-eval tree as JSON
//! nnue stability [<tsfen>] [--net F] [--depth D] [--time-ms T]
//!                                           depth ladder: score/best-move deltas
//! nnue critical <games.db> [--net F] [--threshold N] [--limit G] [--top N]
//!                                           biggest evaluation swings in
//!                                           recorded selfplay games
//! nnue pieces <games.db> [--limit G] [--top N] [--csv F]
//!                                           piece interaction matrix (301×301)
//! nnue ablate [<tsfen>|--positions F] [--net F] [--depth D]
//!                                           search each position with one
//!                                           technique disabled at a time
//! ```
//!
//! A `<net>` argument can be a raw `.tkn` or a zstd-compressed `.tkn.zst`;
//! `Network::load` detects the format from the file contents.

use std::fmt::Write as FmtWrite;
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Instant;

use taikyokushogi::nnue::{
    arch::ArchSpec,
    classes,
    dump::{dump_position, thinned},
    format::ZSTD_MAGIC,
};
use taikyokushogi::{Board, Network};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }
}

/// Display-only `u64 -> f64` helper. File sizes and timings are far below
/// 2^53, so the cast is exact for every value this tool can produce.
#[allow(clippy::cast_precision_loss)]
fn display_f64(v: u64) -> f64 {
    v as f64
}

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("error: {msg}");
    std::process::exit(2);
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(std::string::String::as_str)
}

fn load(path: &str) -> Network {
    Network::load(path).unwrap_or_else(|e| die(format!("cannot load `{path}`: {e}")))
}

/// One step of a seeded random walk (captures preferred half of the time,
/// occasional undo). Returns false when the game is over.
fn step(board: &mut Board, rng: &mut Rng) -> bool {
    if board.game_result().is_some() {
        return false;
    }
    if rng.below(100) < 12 && board.undo() {
        return true;
    }
    let moves = board.legal_moves();
    if moves.is_empty() {
        return false;
    }
    let tactical: Vec<usize> = (0..moves.len())
        .filter(|&i| {
            let r = moves[i].raw();
            r.captured_piece != 0 || r.mid_piece != 0 || r.range_cap || r.promotion || r.is_igui
        })
        .collect();
    let i = if !tactical.is_empty() && rng.below(2) == 0 {
        tactical[rng.below(tactical.len())]
    } else {
        rng.below(moves.len())
    };
    board.apply(&moves[i]);
    true
}

fn cmd_classes() {
    let map = classes::generate_class_map();
    print!("{}", classes::describe(&map));
    println!("{} classes", classes::num_classes(&map));
}

fn cmd_gen_classes(args: &[String]) {
    let path = flag(args, "--arch").unwrap_or("rules/nnue_arch.json");
    let old: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(serde_json::Value::Null);
    let thresholds: Vec<u64> = match flag(args, "--thresholds") {
        Some(t) => t
            .split(',')
            .map(|x| x.trim().parse().unwrap_or_else(|_| die("bad --thresholds")))
            .collect(),
        None => old["thresholds_pieces"]
            .as_array()
            .map(|a| a.iter().filter_map(serde_json::Value::as_u64).collect())
            .filter(|v: &Vec<u64>| v.len() == 7)
            .unwrap_or_else(|| vec![102, 203, 304, 405, 506, 607, 708]),
    };
    let eval_limit = old["eval_limit"].as_i64().unwrap_or(250_000);
    let map = classes::generate_class_map();
    let cm: Vec<String> = map.iter().map(std::string::ToString::to_string).collect();
    let th: Vec<String> = thresholds
        .iter()
        .map(std::string::ToString::to_string)
        .collect();
    let json = format!(
        "{{\n  \"format\": \"TKN1\",\n  \"version\": 2,\n  \"num_squares\": 1296,\n  \"l1\": 256,\n  \"out_buckets\": 8,\n  \"ft_shift\": 6,\n  \"fv_scale\": 16,\n  \"eval_limit\": {},\n  \"num_classes\": {},\n  \"class_map\": [{}],\n  \"class_values\": [{}],\n  \"thresholds_pieces\": [{}]\n}}\n",
        eval_limit,
        classes::num_classes(&map),
        cm.join(", "),
        classes::class_values(&map)
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        th.join(", ")
    );
    ArchSpec::from_json(&json).unwrap_or_else(|e| die(format!("generated arch is invalid: {e}")));
    std::fs::write(path, json).unwrap_or_else(|e| die(format!("cannot write {path}: {e}")));
    println!(
        "wrote {path} ({} classes, thresholds {:?})",
        classes::num_classes(&map),
        thresholds
    );
}

fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        let _ = write!(s, "{x:02x}");
    }
    s
}

fn cmd_info(path: &str) {
    let size = std::fs::metadata(path).map_or(0, |m| m.len());
    let compressed = std::fs::File::open(path)
        .and_then(|mut f| {
            let mut magic = [0u8; 4];
            f.read_exact(&mut magic)?;
            Ok(magic == ZSTD_MAGIC)
        })
        .unwrap_or(false);
    let net = load(path);
    println!("file        {path} ({:.1} MB)", display_f64(size) / 1e6);
    println!(
        "format      TKN1 v2{}",
        if compressed { " (zstd-compressed)" } else { "" }
    );
    println!("arch hash   {}", hex(net.arch_hash()));
    println!(
        "classes     {} (planes {}, features {})",
        net.num_classes(),
        net.planes(),
        net.dims()
    );
    println!(
        "L1          {}  buckets {}  thresholds {:?}",
        taikyokushogi::nnue::L1,
        taikyokushogi::nnue::OUT_BUCKETS,
        net.thresholds()
    );
    println!("descriptor  {}", ArchSpec::embedded().descriptor());
}

fn cmd_verify(path: &str) {
    let net = Arc::new(load(path));
    let mut board = Board::initial();
    board.set_network(Some(net.clone()));
    let mut rng = Rng(7);
    let mut checked = 0;
    for _ in 0..60 {
        let inc = board.evaluate();
        let mut fresh = Board::from_tsfen(&board.to_tsfen()).unwrap_or_else(|e| die(e));
        fresh.set_network(Some(net.clone()));
        let full = fresh.evaluate();
        if inc != full {
            die(format!(
                "incremental {inc} != refresh {full} after {checked} positions"
            ));
        }
        checked += 1;
        if !step(&mut board, &mut rng) {
            break;
        }
    }
    println!("OK: `{path}` loads; incremental == refresh on {checked} positions");
}

fn cmd_dump(args: &[String]) {
    let net_path = flag(args, "--net").unwrap_or_else(|| die("--net is required"));
    let n: usize = flag(args, "--n").map_or(500, |v| v.parse().unwrap_or_else(|_| die("bad --n")));
    let seed: u64 =
        flag(args, "--seed").map_or(1, |v| v.parse().unwrap_or_else(|_| die("bad --seed")));
    let net = Arc::new(load(net_path));
    let mut out: Box<dyn Write> = match flag(args, "--out") {
        Some(p) => Box::new(std::io::BufWriter::new(
            std::fs::File::create(p).unwrap_or_else(|e| die(format!("cannot create {p}: {e}"))),
        )),
        None => Box::new(std::io::stdout()),
    };
    let mut rng = Rng(seed);
    let mut board = Board::initial();
    board.set_network(Some(net.clone()));
    let mut written = 0usize;
    let mut guard = 0usize;
    while written < n {
        guard += 1;
        if guard > n * 50 {
            die("random walk keeps ending; use a different --seed");
        }
        if !step(&mut board, &mut rng) {
            board = Board::initial();
            board.set_network(Some(net.clone()));
            continue;
        }
        if board.game_result().is_some() {
            continue;
        }
        let thin = args.iter().any(|a| a == "--thin");
        let d = if thin {
            // Keep between 2% and 100% of the non-royal pieces.
            let mut t = thinned(
                &board,
                20 + u32::try_from(rng.below(981)).unwrap_or(0),
                rng.next(),
            );
            t.set_network(Some(net.clone()));
            if t.game_result().is_some() {
                continue;
            }
            dump_position(&t, &net)
        } else {
            dump_position(&board, &net)
        };
        let pieces: Vec<serde_json::Value> = d
            .pieces
            .iter()
            .map(|&(s, p, c)| serde_json::json!([s, p, c]))
            .collect();
        let line = serde_json::json!({
            "stm": d.stm, "bucket": d.bucket, "eval": d.eval,
            "pieces": pieces, "features": [d.features[0], d.features[1]],
        });
        writeln!(out, "{line}").unwrap_or_else(|e| die(e));
        written += 1;
    }
    out.flush().ok();
    eprintln!("wrote {written} positions");
}

/// One line of the `nnue explain` report.
fn explain_line(label: &str, value: &str) {
    println!("{label:<10}{value}");
}

/// `nnue explain <net> [--tsfen FEN] [--plies N] [--seed S]` — Stockfish-style
/// breakdown of one evaluation: bucket, accumulator statistics, PSQT term,
/// dense output and the incremental-vs-refresh parity check.
fn cmd_explain(args: &[String]) {
    let net_path = args.first().filter(|a| !a.starts_with("--")).map_or_else(
        || die("usage: nnue explain <net> [--tsfen FEN] [--plies N] [--seed S]"),
        std::string::String::as_str,
    );
    let net = Arc::new(load(net_path));
    let mut board = Board::initial();
    if let Some(fen) = flag(args, "--tsfen") {
        board = Board::from_tsfen(fen).unwrap_or_else(|e| die(format!("bad --tsfen: {e}")));
    }
    board.set_network(Some(net.clone()));
    // Walk a few random moves so the incrementally-maintained accumulator
    // (not just the from-scratch refresh) is what gets explained.
    let plies: usize =
        flag(args, "--plies").map_or(0, |v| v.parse().unwrap_or_else(|_| die("bad --plies")));
    if plies > 0 {
        let seed: u64 =
            flag(args, "--seed").map_or(7, |v| v.parse().unwrap_or_else(|_| die("bad --seed")));
        let mut rng = Rng(seed);
        let mut walked = 0usize;
        for _ in 0..plies {
            if !step(&mut board, &mut rng) {
                break;
            }
            walked += 1;
        }
        eprintln!("(walked {walked} random plies, seed {seed})");
    }

    let x = taikyokushogi::nnue::explain(&board)
        .unwrap_or_else(|| die("no network attached to the board"));
    let side = if x.side_to_move == 0 {
        "black"
    } else {
        "white"
    };
    explain_line(
        "net",
        &format!(
            "{net_path} ({}, arch hash {})",
            if std::path::Path::new(net_path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("zst"))
            {
                "zstd-compressed"
            } else {
                "raw"
            },
            &hex(net.arch_hash())[..16]
        ),
    );
    explain_line("position", &board.to_tsfen());
    explain_line(
        "pieces",
        &format!(
            "black {}  white {}  ({} total)",
            x.pieces[0], x.pieces[1], x.features
        ),
    );
    explain_line("side", &format!("{side} to move"));
    explain_line(
        "bucket",
        &format!(
            "{}/{}  (thresholds {:?})",
            x.bucket,
            taikyokushogi::nnue::OUT_BUCKETS,
            net.thresholds()
        ),
    );
    for (p, s) in x.acc.iter().enumerate() {
        let name = if p == x.side_to_move as usize {
            "acc[stm]"
        } else {
            "acc[nstm]"
        };
        explain_line(
            name,
            &format!(
                "min {}  max {}  mean {:+.1}  clipped {}@0 {}@127",
                s.min, s.max, s.mean, s.clipped_lo, s.clipped_hi
            ),
        );
    }
    explain_line(
        "psqt",
        &format!(
            "stm {:+}  nstm {:+}  term (diff/2) {:+}",
            x.psqt[x.side_to_move as usize],
            x.psqt[(x.side_to_move as usize) ^ 1],
            x.psqt_term
        ),
    );
    explain_line("dense", &format!("out {:+}", x.dense_out));
    explain_line(
        "raw",
        &format!(
            "({psqt} + {dense}) / {} = {raw}",
            taikyokushogi::nnue::FV_SCALE,
            psqt = x.psqt_term,
            dense = x.dense_out,
            raw = x.raw_total
        ),
    );
    explain_line("eval", &format!("{}", x.eval));
    if x.refresh_eval == x.eval {
        explain_line("parity", &format!("incremental == refresh ({})", x.eval));
    } else {
        explain_line(
            "parity",
            &format!(
                "MISMATCH: incremental {} != refresh {}",
                x.eval, x.refresh_eval
            ),
        );
    }
    // Hand-crafted evaluator on the same position, for reference.
    let mut classic = board.clone();
    classic.set_network(None);
    let over = board.game_result().is_some();
    explain_line(
        "classic",
        &format!(
            "{} (hand-crafted{})",
            classic.evaluate(),
            if over {
                "; position is over — mate/draw scores"
            } else {
                ""
            }
        ),
    );
}

fn cmd_bench(path: Option<&str>) {
    let net = Arc::new(path.map_or_else(|| Network::random(1), load));
    let mut board = Board::initial();
    let mut rng = Rng(3);
    for _ in 0..40 {
        if !step(&mut board, &mut rng) {
            break;
        }
    }
    board.set_network(Some(net.clone()));
    let iters = 20_000u32;
    let t = Instant::now();
    let mut acc = 0i64;
    for _ in 0..iters {
        acc += i64::from(board.evaluate());
    }
    let ev = t.elapsed().as_secs_f64() / f64::from(iters);

    let t = Instant::now();
    let refreshes = 200u32;
    for _ in 0..refreshes {
        board.set_network(None);
        board.set_network(Some(net.clone()));
    }
    let rf = t.elapsed().as_secs_f64() / f64::from(refreshes);

    let moves = board.legal_moves();
    let t = Instant::now();
    let au_iters = 2_000u32;
    for i in 0..au_iters {
        board.apply(&moves[i as usize % moves.len()]);
        board.undo();
    }
    let au_nnue = t.elapsed().as_secs_f64() / f64::from(au_iters);
    board.set_network(None);
    let t = Instant::now();
    for i in 0..au_iters {
        board.apply(&moves[i as usize % moves.len()]);
        board.undo();
    }
    let au_classic = t.elapsed().as_secs_f64() / f64::from(au_iters);

    println!(
        "evaluate()  incremental {:8.2} us  ({:.0} evals/s)",
        ev * 1e6,
        1.0 / ev
    );
    println!("full refresh            {:8.2} us", rf * 1e6);
    println!("apply+undo  with NNUE   {:8.2} us", au_nnue * 1e6);
    println!("apply+undo  classic     {:8.2} us", au_classic * 1e6);
    if acc == i64::MIN {
        println!();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = if args.is_empty() { &[][..] } else { &args[1..] };
    match args.first().map(std::string::String::as_str) {
        Some("classes") => cmd_classes(),
        Some("gen-classes") => cmd_gen_classes(rest),
        Some("info") => cmd_info(
            rest.first()
                .unwrap_or_else(|| die("usage: nnue info <net>")),
        ),
        Some("verify") => cmd_verify(
            rest.first()
                .unwrap_or_else(|| die("usage: nnue verify <net>")),
        ),
        Some("random-net") => {
            let out = rest
                .first()
                .unwrap_or_else(|| die("usage: nnue random-net <out> [--seed N]"));
            let seed: u64 =
                flag(rest, "--seed").map_or(1, |v| v.parse().unwrap_or_else(|_| die("bad --seed")));
            Network::random(seed).save(out).unwrap_or_else(|e| die(e));
            println!("wrote {out} (random weights, seed {seed}; NOT a playing network)");
        }
        // Stockfish-style `export_net`: load (raw or zstd) and write raw TKN1.
        // Handy for unpacking a shipped `.tkn.zst` or re-saving an attached net.
        Some("export") => {
            let input = rest
                .first()
                .unwrap_or_else(|| die("usage: nnue export <input.tkn[.zst]> <output.tkn>"));
            let output = rest
                .get(1)
                .unwrap_or_else(|| die("usage: nnue export <input.tkn[.zst]> <output.tkn>"));
            let net = Network::load(input).unwrap_or_else(|e| die(e));
            net.save(output).unwrap_or_else(|e| die(e));
            println!("wrote {output} (raw TKN1 v2)");
        }
        Some("gpu") => {
            #[cfg(feature = "gpu-detect")]
            {
                println!("GPU/graphics adapters detected by wgpu (Vulkan/Metal/DX12/GL):");
                println!("{}", taikyokushogi::gpu::report());
            }
            #[cfg(not(feature = "gpu-detect"))]
            die("nnue gpu needs GPU detection: cargo build --features gpu-detect --bin nnue");
        }
        // GPU training through burn's Wgpu backend (Vulkan/Metal/DX12).
        #[cfg(feature = "gpu-wgpu")]
        Some("gpu-train") => {
            let usage = "usage: nnue gpu-train <data-dir> <out.tkn> [epochs] [batch] [samples|0=all] [init.tkn] [--debug] [--lr N] [--lambda N] [--scale N] [--seed N] [--max-abs-score N] [--val-fraction N] [--checkpoint PATH] [--checkpoint-best PATH] [--log-csv PATH] [--bucket-balance] [--device-check]";
            let data = rest.first().unwrap_or_else(|| die(usage));
            let out = rest.get(1).unwrap_or_else(|| die(usage));
            let mut cfg = taikyokushogi::gpu_train::TrainConfig::new(data, out);
            // Positional compat: <data> <out> [epochs] [batch] [samples] [init]
            if let Some(v) = rest.get(2).filter(|v| !v.starts_with("--")) {
                if let Ok(n) = v.parse() {
                    cfg.epochs = n;
                }
            }
            if let Some(v) = rest.get(3).filter(|v| !v.starts_with("--")) {
                if let Ok(n) = v.parse() {
                    cfg.batch = n;
                }
            }
            if let Some(v) = rest.get(4).filter(|v| !v.starts_with("--")) {
                if let Ok(n) = v.parse() {
                    cfg.max_samples = n;
                }
            }
            if let Some(v) = rest.get(5).filter(|v| !v.starts_with("--")) {
                cfg.init = Some(std::path::PathBuf::from(v));
            }
            // Flags override positionals.
            let mut i = 2usize;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--debug" => cfg.verbose = true,
                    "--bucket-balance" => cfg.bucket_balance = true,
                    "--device-check" => cfg.device_check = true,
                    "--lr" => {
                        i += 1;
                        cfg.lr = rest.get(i).and_then(|v| v.parse().ok()).unwrap_or(cfg.lr);
                    }
                    "--lambda" => {
                        i += 1;
                        cfg.lambda = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.lambda);
                    }
                    "--scale" => {
                        i += 1;
                        cfg.scale = rest.get(i).and_then(|v| v.parse().ok());
                    }
                    "--seed" => {
                        i += 1;
                        cfg.seed = rest.get(i).and_then(|v| v.parse().ok()).unwrap_or(cfg.seed);
                    }
                    "--max-abs-score" => {
                        i += 1;
                        cfg.max_abs_score = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.max_abs_score);
                    }
                    "--val-fraction" => {
                        i += 1;
                        cfg.val_fraction = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.val_fraction);
                    }
                    "--epochs" => {
                        i += 1;
                        cfg.epochs = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.epochs);
                    }
                    "--batch" => {
                        i += 1;
                        cfg.batch = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.batch);
                    }
                    "--samples" => {
                        i += 1;
                        cfg.max_samples = rest
                            .get(i)
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(cfg.max_samples);
                    }
                    "--init" => {
                        i += 1;
                        if let Some(v) = rest.get(i) {
                            cfg.init = Some(std::path::PathBuf::from(v));
                        }
                    }
                    "--checkpoint" => {
                        i += 1;
                        if let Some(v) = rest.get(i) {
                            cfg.checkpoint = Some(std::path::PathBuf::from(v));
                        }
                    }
                    "--checkpoint-best" => {
                        i += 1;
                        if let Some(v) = rest.get(i) {
                            cfg.checkpoint_best = Some(std::path::PathBuf::from(v));
                        }
                    }
                    "--log-csv" => {
                        i += 1;
                        if let Some(v) = rest.get(i) {
                            cfg.log_csv = Some(std::path::PathBuf::from(v));
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            taikyokushogi::gpu_train::run(&cfg).unwrap_or_else(|e| die(e));
        }
        #[cfg(not(feature = "gpu-wgpu"))]
        Some("gpu-train") => die("GPU training needs: cargo build --features gpu-wgpu --bin nnue"),
        Some("dump-positions") => cmd_dump(rest),
        Some("explain") => cmd_explain(rest),
        Some("bench") => cmd_bench(rest.first().map(std::string::String::as_str)),
        Some("multipv") => taikyokushogi::research::multipv::run(rest).unwrap_or_else(|e| die(e)),
        Some("tree") => taikyokushogi::research::tree::run(rest).unwrap_or_else(|e| die(e)),
        Some("stability") => {
            taikyokushogi::research::stability::run(rest).unwrap_or_else(|e| die(e));
        }
        #[cfg(feature = "research-db")]
        Some("critical") => taikyokushogi::research::critical::run(rest).unwrap_or_else(|e| die(e)),
        #[cfg(not(feature = "research-db"))]
        Some("critical") => die("critical needs: cargo build --features research-db --bin nnue"),
        #[cfg(feature = "research-db")]
        Some("pieces") => taikyokushogi::research::pieces::run(rest).unwrap_or_else(|e| die(e)),
        #[cfg(not(feature = "research-db"))]
        Some("pieces") => die("pieces needs: cargo build --features research-db --bin nnue"),
        Some("ablate") => taikyokushogi::research::ablate::run(rest).unwrap_or_else(|e| die(e)),
        _ => {
            eprintln!(
                "usage: nnue <classes|gen-classes|info|verify|random-net|export|gpu|gpu-train|dump-positions|explain|bench|multipv|tree|stability|critical|pieces|ablate> ..."
            );
            std::process::exit(if args.is_empty() { 0 } else { 2 });
        }
    }
}
