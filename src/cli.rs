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
//! Interactive command-line interface for the Taikyoku Shogi engine.
//!
//! A real user-facing CLI (not just a debug harness): play against the
//! engine, inspect positions, run searches and perft, benchmark components,
//! and toggle the evaluation backend.
//!
//! ## Coordinate notation
//! Squares are `file + rank`, following the TSFEN listing order:
//!   - files: `a`–`z` for columns 1–26, `A`–`J` for columns 27–36
//!   - rank: row number + 1, counted from the TOP (row 0 = rank 1)
//!   - a move is `from` + `to` (e.g. `f19f20`), optional `+` suffix promotes
//!   - numeric form: `18,17-19,17` (row,col 1-based)
//!   - igui (capture without moving) is written `from`=`to` (e.g. `c5c5`)
//!
//! ## Commands
//!   help | ?                    command list
//!   new | startpos | usinewgame reset to the initial position (clears the TT)
//!   position <tsfen> [moves ...]
//!                               load a TSFEN (or `startpos`) + optional moves
//!   board | d | display         print the board
//!   status                      side, material, counters, TT/net, result
//!   legal [<square>]            list legal moves (optionally from one square)
//!   move <mv>                   apply a move (`f19f20`, `f19f20+`, `c5=c5`, ...)
//!   undo [N]                    take back the last N plies
//!   go [depth N | movetime MS | threads N | multipv N]
//!      [searchmoves <mv>...]    search and print the best move (no auto-apply)
//!   root [N] | analysis [N]     root candidates from the last / a fresh search
//!   play <black|white|both>     engine plays the given side after your moves
//!   stop                        engine stops auto-playing
//!   eval                        static evaluation (active backend)
//!   perft <N> | divide <N>      node count / per-root-move breakdown
//!   piece <abbrev> | pieces     piece database (one entry / filtered list)
//!   bench | bench search [D]    micro-benchmark / deterministic regression bench
//!   debug analyze|position|move|eval|nnue|search|runtime
//!                               deep position, move, eval, search and CPU diagnostics
//!   simd                        short SIMD dispatch/CPU diagnostic
//!   hashfull | tt               transposition-table size and occupancy
//!   clear | clear-hash          reset TT, killers, history and root cache
//!   preset <name>               production|minimal|classic search config
//!   setoption <key> <value>     depth, movetime, threads, hash, net, config
//!   fen | tsfen                 print the current TSFEN
//!   history | moves             list the moves played in this session
//!   hint                        search and print the best move (= `go`)
//!   save <file> | load <file>   save/load the game (TSFEN + moves) as JSON
//!   selfplay ...                engine-vs-engine games (threads/nets per side)
//!   match ... | sprt ...        Elo estimate / SPRT between two configs
//!   tournament ...              round-robin / gauntlet standings
//!   about | compiler | version  build and configuration info
//!   quit | exit
//!
//! ## Command-line flags (non-interactive)
//! ```
//! taikyokushogi-cli [--depth N] [--movetime MS] [--threads N] [--hash MiB]
//!                   [--net FILE] [--config production|minimal|classic]
//!                   [--position <tsfen>|startpos] [--go | --perft N]
//!                   [--no-<technique>]... [COMMANDS...]
//! ```
//! `TAIKYOKU_NET` supplies the default network (as in the server and USI
//! front-end). Remaining arguments are interactive commands (`&&`-chained),
//! e.g. `taikyokushogi-cli --threads 4 "position <tsfen>" && go depth 6`.
//! Run `taikyokushogi-cli --help` for the full usage.
//!
//! Run: `taikyokushogi-cli` (REPL), or `taikyokushogi-cli perft 2` etc.

use std::fmt::Write;
use std::io::{BufRead, Write as IoWrite};
use std::sync::Arc;
use taikyokushogi::elo::{
    self, EngineConfig, MatchConfig, Sprt, TournamentConfig, TournamentEngine,
};
use taikyokushogi::search::Searcher;
use taikyokushogi::search::params::SearchConfig;
use taikyokushogi::{Board, Color, Move};

// ── Engine configuration ────────────────────────────────────────
#[derive(Clone, Copy, PartialEq, Debug)]
enum EngineSide {
    None,
    Black,
    White,
    Both,
}

struct Options {
    depth: u32,
    movetime: u64,
    /// NNUE network used by the engine (`None` = hand-crafted evaluator).
    net: Option<Arc<taikyokushogi::Network>>,
    /// Path the network was loaded from, for `status`/`about`/`save`.
    net_path: Option<String>,
    engine_side: EngineSide,
    /// Lazy SMP workers used by `go` / the engine's own turns (1 = plain
    /// single-threaded search).
    threads: usize,
    /// Technique on/off switches — every search technique can be independently
    /// enabled/disabled for testing, A/B experiments, or precise ablation
    /// studies. Defaults to production (all on).
    cfg: SearchConfig,
    /// One persistent searcher for the whole session. Keeping it alive keeps
    /// the transposition table and the ordering heuristics warm between moves
    /// (the same design the USI front-end uses); `clear` resets them.
    searcher: Searcher,
    /// Requested transposition-table size, mirrored so switching presets does
    /// not have to allocate the current table just to read its size.
    hash_mb: usize,
}

impl Options {
    /// Build an `Options` with the given `SearchConfig`.
    fn with_config(cfg: SearchConfig) -> Self {
        Options {
            depth: 3,
            movetime: 0,
            net: None,
            net_path: None,
            engine_side: EngineSide::None,
            threads: taikyokushogi::search::DEFAULT_THREADS,
            cfg,
            searcher: Searcher::with_config(cfg),
            hash_mb: taikyokushogi::search::params::tt_default_mb(),
        }
    }

    /// Rebuild the persistent searcher with a different technique set,
    /// preserving the transposition-table size.
    fn set_config(&mut self, cfg: SearchConfig) {
        let mb = self.hash_mb;
        self.cfg = cfg;
        self.searcher = Searcher::with_config(cfg);
        let _ = self.searcher.set_hash_mb(mb);
    }

    /// Attach the session's evaluator to a (new or reloaded) board.
    fn sync_network(&self, board: &mut Board) {
        board.set_network(self.net.clone());
    }

    /// Load a network (or `none`) and attach it to the current board.
    /// Returns an error message on failure, leaving the previous net in place.
    fn set_network(&mut self, board: &mut Board, path: &str) -> Result<(), String> {
        if matches!(
            path.to_ascii_lowercase().as_str(),
            "none" | "off" | "classic" | ""
        ) {
            self.net = None;
            self.net_path = None;
            self.sync_network(board);
            return Ok(());
        }
        let net = taikyokushogi::Network::load(path).map_err(|e| e.to_string())?;
        self.net = Some(Arc::new(net));
        self.net_path = Some(path.to_string());
        self.sync_network(board);
        Ok(())
    }

    /// Resize the persistent searcher's transposition table.
    fn set_hash_mb(&mut self, mb: usize) -> usize {
        let actual = self.searcher.set_hash_mb(mb);
        self.hash_mb = actual;
        actual
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::with_config(SearchConfig::production())
    }
}

// ── Coordinate parsing ──────────────────────────────────────────
fn file_char(col: usize) -> char {
    if col < 26 {
        char::from(b'a' + u8::try_from(col).unwrap_or(25))
    } else {
        char::from(b'A' + u8::try_from(col - 26).unwrap_or(9))
    }
}

fn parse_file(c: char) -> Option<usize> {
    if c.is_ascii_lowercase() {
        let v = c as usize - 'a' as usize;
        if v < 26 { Some(v) } else { None }
    } else if c.is_ascii_uppercase() {
        let v = c as usize - 'A' as usize;
        if v < 10 { Some(v + 26) } else { None }
    } else {
        None
    }
}

/// Algebraic `f19` or numeric `18,17` (row,col 1-based) -> (row, col).
fn parse_square(tok: &str) -> Option<(usize, usize)> {
    let tok = tok.trim();
    if let Some((r, c)) = tok.split_once(',') {
        let row: usize = r.trim().parse().ok()?;
        let col: usize = c.trim().parse().ok()?;
        return if (1..=36).contains(&row) && (1..=36).contains(&col) {
            Some((row - 1, col - 1))
        } else {
            None
        };
    }
    let mut chars = tok.chars();
    let file = parse_file(chars.next()?)?;
    let rank: usize = chars.as_str().parse().ok()?;
    if (1..=36).contains(&rank) {
        Some((rank - 1, file))
    } else {
        None
    }
}

fn sq_name(row: usize, col: usize) -> String {
    format!("{}{}", file_char(col), row + 1)
}

fn move_name(m: &Move) -> String {
    let r = m.raw();
    let mut s = format!(
        "{}{}",
        sq_name((r.from_sq / 36) as usize, (r.from_sq % 36) as usize),
        sq_name((r.to_sq / 36) as usize, (r.to_sq % 36) as usize)
    );
    if r.promotion {
        s.push('+');
    }
    s
}

/// Match a user move string against the legal move list.
///
/// Accepts the same spellings as the USI front-end and the library parser:
/// `f19f20`, `f19-f20`, `f19f20+`, the igui forms `c5c5` / `c5=c5`, and the
/// numeric form `19,6-20,6`. When several legal moves share a from/to pair
/// (lion mid-captures, igui victims, range captures) the most valuable
/// combined capture is chosen — the same rule the engine uses when it prints
/// `bestmove`.
///
/// Returns Err with a helpful message on failure.
fn parse_move(board: &Board, s: &str) -> Result<Move, String> {
    let s = s.trim();
    let promo_suffix = s.ends_with('+');
    let body = s.trim_end_matches('+').trim();
    if body.is_empty() {
        return Err("empty move".into());
    }

    let (from, to) = if body.contains(',') {
        // numeric form: `row,col-row,col` (also tolerate spaces instead of the dash)
        let cleaned = body.replace('-', " ");
        let nums: Vec<usize> = cleaned
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .map(|p| p.trim().parse().map_err(|_| format!("bad number `{p}`")))
            .collect::<Result<_, _>>()?;
        if nums.len() != 4 {
            return Err(format!(
                "numeric moves need 4 numbers: `row,col-row,col`, got `{body}`"
            ));
        }
        for n in &nums {
            if *n < 1 || *n > 36 {
                return Err(format!("square `{n}` is off the 36x36 board"));
            }
        }
        ((nums[0] - 1, nums[1] - 1), (nums[2] - 1, nums[3] - 1))
    } else {
        // algebraic: letter + digits, letter + digits. `=` is an explicit
        // igui separator; dashes are ignored.
        let (a, b) = if let Some((a, b)) = body.split_once('=') {
            (a.trim().to_string(), b.trim().to_string())
        } else {
            let body = body.replace('-', "");
            let mut segments = Vec::new();
            let mut cur = String::new();
            for ch in body.chars() {
                if !cur.is_empty()
                    && parse_file(ch).is_some()
                    && cur.chars().last().is_some_and(|c| c.is_ascii_digit())
                {
                    segments.push(cur.clone());
                    cur.clear();
                }
                cur.push(ch);
            }
            segments.push(cur);
            if segments.len() != 2 {
                return Err(format!("cannot parse move `{s}` (expected e.g. `f19f20`)"));
            }
            (segments[0].clone(), segments[1].clone())
        };
        (
            parse_square(&a).ok_or_else(|| format!("bad square `{a}`"))?,
            parse_square(&b).ok_or_else(|| format!("bad square `{b}`"))?,
        )
    };

    let legal = board.legal_moves();
    let mut matching: Vec<Move> = legal
        .iter()
        .filter(|m| {
            let r = m.raw();
            let f = (r.from_sq as usize / 36, r.from_sq as usize % 36);
            let t = (r.to_sq as usize / 36, r.to_sq as usize % 36);
            f == from && t == to
        })
        .copied()
        .collect();

    if matching.is_empty() {
        // helpful hint: moves FROM that square
        let from_moves: Vec<String> = legal
            .iter()
            .filter(|m| {
                let r = m.raw();
                (r.from_sq as usize / 36, r.from_sq as usize % 36) == from
            })
            .take(8)
            .map(move_name)
            .collect();
        return Err(if from_moves.is_empty() {
            format!("no legal moves from {}", sq_name(from.0, from.1))
        } else {
            format!(
                "`{}` is not legal. Moves from {}: {}",
                s,
                sq_name(from.0, from.1),
                from_moves.join(", ")
            )
        });
    }

    // from == to is an igui (capture without moving). Elsewhere a plain move
    // wins over an igui variant if both somehow match.
    if from == to {
        matching.retain(|m| m.raw().is_igui);
        if matching.is_empty() {
            return Err(format!("no igui move matches `{s}`"));
        }
    } else {
        let plain: Vec<Move> = matching
            .iter()
            .copied()
            .filter(|m| !m.raw().is_igui)
            .collect();
        if !plain.is_empty() {
            matching = plain;
        }
    }

    // When both promoting and non-promoting variants exist the `+` decides.
    let promo_variants = matching.iter().filter(|m| m.raw().promotion).count();
    if promo_variants > 0 && promo_variants < matching.len() {
        matching.retain(|m| m.raw().promotion == promo_suffix);
        if matching.is_empty() {
            return Err(format!(
                "`{s}`: add `+` to promote, remove it to keep the piece"
            ));
        }
    }

    // Still ambiguous (lion mid square, igui victim, range capture): prefer
    // the most valuable combined capture; ties keep generation order.
    if matching.len() > 1 {
        matching.sort_by_key(|m| {
            let r = m.raw();
            -(i64::from(r.caps_value)
                + i64::from(taikyokushogi::piece_info_by_id(r.captured_piece).value)
                + i64::from(taikyokushogi::piece_info_by_id(r.mid_piece).value))
        });
    }
    Ok(matching[0])
}

// ── Command execution ───────────────────────────────────────────
/// Print a `bestmove` line for the position and return the raw result.
///
/// Uses the session's persistent [`Searcher`] (so the transposition table and
/// ordering heuristics stay warm) and honours the requested Lazy-SMP worker
/// count. The `bestmove ... score ... nodes ... time ...` prefix is kept
/// stable: external harnesses (`examples/version_race`) parse it.
fn cmd_go(
    board: &mut Board,
    opt: &mut Options,
    depth: u32,
    movetime: u64,
    threads: usize,
) -> taikyokushogi::SearchResult {
    opt.sync_network(board);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let r = board.search_with_info(
        &mut opt.searcher,
        threads,
        taikyokushogi::search::StopSearch {
            depth,
            time_limit_ms: movetime,
            stop: &stop,
            on_iter: None,
        },
    );
    match &r.best_move {
        Some(m) => {
            // igui victims and lion mid-capture squares are not visible in
            // the from/to name; emit them as a separate `mid` token so
            // scripted consumers (version_race) can replay the exact move.
            // Parsers that only read the first token are unaffected.
            let mid = match m.mid_sq() {
                Some(sq) => format!(" mid {}{}", file_char(sq % 36), sq / 36 + 1),
                None => String::new(),
            };
            println!(
                "bestmove {}{} score {} nodes {} time {}ms",
                move_name(m),
                mid,
                r.score,
                r.nodes,
                r.time_ms
            );
        }
        None => println!("bestmove none (no legal moves) score {}", r.score),
    }
    r
}

/// Print the best root moves from the most recent search on the session
/// searcher (same data the web UI's scored search tree shows).
fn print_root_candidates(opt: &Options, n: usize) {
    let roots = taikyokushogi::searcher_root_candidates(&opt.searcher, n);
    if roots.is_empty() {
        println!("no root candidates yet — run `go` first");
        return;
    }
    println!("--- root candidates (last search) ---");
    for (i, (mv, score)) in roots.iter().enumerate() {
        println!("{:>3}. {} {:+}", i + 1, move_name(mv), score);
    }
}

fn engine_turn(board: &mut Board, opt: &mut Options) -> Option<String> {
    let side = board.side_to_move();
    let engine_moves = match opt.engine_side {
        EngineSide::None => return None,
        EngineSide::Black => side == Color::Black,
        EngineSide::White => side == Color::White,
        EngineSide::Both => true,
    };
    if !engine_moves {
        return None;
    }
    opt.sync_network(board);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let r = board.search_with_info(
        &mut opt.searcher,
        opt.threads,
        taikyokushogi::search::StopSearch {
            depth: opt.depth,
            time_limit_ms: opt.movetime,
            stop: &stop,
            on_iter: None,
        },
    );
    if let Some(m) = r.best_move {
        let name = move_name(&m);
        board.apply(&m);
        println!(
            "[engine {}] {}  (score {}, nodes {}, {}ms)",
            if side == Color::Black {
                "black"
            } else {
                "white"
            },
            name,
            r.score,
            r.nodes,
            r.time_ms
        );
        Some(name)
    } else {
        println!("[engine] no legal moves — side to move loses");
        None
    }
}

/// `perft n` plus the Stockfish-style `perft divide n` breakdown.
fn run_perft(board: &mut Board, depth: u32) {
    let t = std::time::Instant::now();
    let n = board.perft(depth);
    let ms = t.elapsed().as_millis().max(1);
    let mnps_x10 = n.saturating_mul(10_000) / u64::try_from(ms).unwrap_or(u64::MAX) / 1_000;
    println!(
        "perft({}) = {}  ({}ms, {}.{} Mnps)",
        depth,
        n,
        ms,
        mnps_x10 / 10,
        mnps_x10 % 10
    );
}

fn run_perft_divide(board: &mut Board, depth: u32) {
    if depth == 0 {
        println!("perft(0) = 1");
        return;
    }
    let moves = board.legal_moves();
    if moves.is_empty() {
        println!("perft({depth}) = 0 (no legal moves)");
        return;
    }
    let t = std::time::Instant::now();
    let mut total = 0u64;
    for m in &moves {
        let name = move_name(m);
        board.apply(m);
        let nodes = if depth == 1 {
            1
        } else {
            board.perft(depth - 1)
        };
        board.undo();
        total += nodes;
        println!("{name}: {nodes}");
    }
    let ms = t.elapsed().as_millis().max(1);
    let mnps_x10 = total.saturating_mul(10_000) / u64::try_from(ms).unwrap_or(u64::MAX) / 1_000;
    println!(
        "---\nperft({depth}) = {total}  ({ms}ms, {}.{} Mnps, {} roots)",
        mnps_x10 / 10,
        mnps_x10 % 10,
        moves.len()
    );
}

fn check_terminal(board: &Board) {
    if let Some(result) = board.game_result() {
        println!(">>> GAME OVER: {result}");
    }
}

/// Per-game progress callback used by `selfplay` / `match` / `sprt`.
fn print_game_result(game: usize, result: taikyokushogi::GameResult, a_was_white: bool) {
    let winner = match result {
        taikyokushogi::GameResult::BlackWins => {
            if a_was_white {
                "B"
            } else {
                "A"
            }
        }
        taikyokushogi::GameResult::WhiteWins => {
            if a_was_white {
                "A"
            } else {
                "B"
            }
        }
        taikyokushogi::GameResult::Draw => "draw",
    };
    println!("  game {}: {}", game + 1, winner);
}

// ── Save / load ─────────────────────────────────────────────────
#[derive(serde::Serialize, serde::Deserialize)]
struct GameFile {
    /// Current position in TSFEN.
    tsfen: String,
    /// Move list of this session (informational, in CLI notation).
    #[serde(default)]
    moves: Vec<String>,
    /// Side to move ("b" / "w").
    side: String,
    /// Full-move number.
    move_number: u32,
}

fn save_game(path: &str, board: &Board, hist: &[String]) -> Result<(), String> {
    let gf = GameFile {
        tsfen: board.to_tsfen(),
        moves: hist.to_vec(),
        side: if board.side_to_move() == Color::Black {
            "b".into()
        } else {
            "w".into()
        },
        move_number: board.move_number(),
    };
    let json = serde_json::to_string_pretty(&gf).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

fn load_game(path: &str, board: &mut Board, hist: &mut Vec<String>) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let gf: GameFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    *board = Board::from_tsfen(&gf.tsfen)?;
    *hist = gf.moves;
    Ok(())
}

/// Keywords shared by the `selfplay`, `match` and `sprt` commands (from the
/// point where their positional arguments end):
/// `movetime <MS>` / `movetimeA <MS>` / `movetimeB <MS>`, `maxplies <N>`,
/// `threadsA <N>`, `threadsB <N>`, `net <FILE>` / `netA <FILE>` /
/// `netB <FILE>` (`.tkn` or `.tkn.zst`, `none` = hand-crafted),
/// `open <K>` (random opening plies), `seed <S>` (opening randomizer seed) —
/// all case-insensitive, unknown keywords warn and are ignored.
///
/// `movetime` / `max_plies` stay `None` when absent so every command keeps
/// its own fallback. `threads*` default to 1 (plain single-threaded search).
struct MatchKeywords {
    movetime: Option<u64>,
    movetime_a: Option<u64>,
    movetime_b: Option<u64>,
    max_plies: Option<u32>,
    threads_a: usize,
    threads_b: usize,
    opening: Option<u32>,
    seed: Option<u64>,
    net_a: Option<String>,
    net_b: Option<String>,
}

fn parse_match_keywords(tokens: &[&str]) -> MatchKeywords {
    let mut kw = MatchKeywords {
        movetime: None,
        movetime_a: None,
        movetime_b: None,
        max_plies: None,
        threads_a: 1,
        threads_b: 1,
        opening: None,
        seed: None,
        net_a: None,
        net_b: None,
    };
    let mut it = tokens.iter();
    while let Some(k) = it.next() {
        match k.to_ascii_lowercase().as_str() {
            "movetime" => kw.movetime = it.next().and_then(|v| v.parse().ok()),
            "movetimea" => kw.movetime_a = it.next().and_then(|v| v.parse().ok()),
            "movetimeb" => kw.movetime_b = it.next().and_then(|v| v.parse().ok()),
            "maxplies" => kw.max_plies = it.next().and_then(|v| v.parse().ok()),
            "open" => kw.opening = it.next().and_then(|v| v.parse().ok()),
            "seed" => kw.seed = it.next().and_then(|v| v.parse().ok()),
            "net" => {
                let path = it.next().map(|v| (*v).to_string());
                kw.net_a.clone_from(&path);
                kw.net_b = path;
            }
            "neta" => kw.net_a = it.next().map(|v| (*v).to_string()),
            "netb" => kw.net_b = it.next().map(|v| (*v).to_string()),
            "threadsa" => match it.next().and_then(|v| v.parse::<usize>().ok()) {
                Some(n) if n >= 1 => kw.threads_a = n,
                Some(_) => println!("error: threads must be >= 1 (keeping {})", kw.threads_a),
                None => println!("error: usage `threadsA <N>`"),
            },
            "threadsb" => match it.next().and_then(|v| v.parse::<usize>().ok()) {
                Some(n) if n >= 1 => kw.threads_b = n,
                Some(_) => println!("error: threads must be >= 1 (keeping {})", kw.threads_b),
                None => println!("error: usage `threadsB <N>`"),
            },
            other => println!("warning: ignored `{other}`"),
        }
    }
    kw
}

/// Number of leading numeric tokens in a `selfplay`/`sprt` argument list.
///
/// Those commands take optional positional numbers; the keyword section starts
/// at the first non-numeric token. Without this, writing `selfplay 2 3 200
/// threadsA 4` would make the keyword scanner start one token too late and
/// silently ignore `threadsA`.
fn keyword_start(tokens: &[&str]) -> usize {
    tokens
        .iter()
        .take_while(|t| t.parse::<f64>().is_ok())
        .count()
}

/// Load a match-side network by path. `None`/`none` means hand-crafted;
/// a load failure warns and falls back to hand-crafted instead of aborting
/// a long match.
fn load_match_net(side: &str, path: Option<&str>) -> Option<Arc<taikyokushogi::Network>> {
    let path = path?;
    if path.is_empty() || path.eq_ignore_ascii_case("none") {
        return None;
    }
    match taikyokushogi::Network::load(path) {
        Ok(n) => Some(Arc::new(n)),
        Err(e) => {
            println!("warning: cannot load {side} network `{path}`: {e} (using hand-crafted)");
            None
        }
    }
}

/// Human-readable evaluator label for match/SPRT headers.
fn net_label(path: Option<&str>) -> &str {
    match path {
        None => "hand-crafted",
        Some(p) if p.eq_ignore_ascii_case("none") => "hand-crafted",
        Some(p) => p,
    }
}

fn match_engine_config(
    depth: u32,
    time_ms: u64,
    threads: usize,
    net: Option<Arc<taikyokushogi::Network>>,
) -> EngineConfig {
    EngineConfig {
        depth,
        nodes: 0,
        time_ms,
        net,
        threads,
    }
}

/// Parse one tournament engine spec `name:depth[:movetime_ms]`.
fn parse_tournament_engine(spec: &str) -> Option<TournamentEngine> {
    let mut parts = spec.split(':');
    let name = parts.next()?;
    let depth: u32 = parts.next()?.parse().ok()?;
    if name.is_empty() {
        return None;
    }
    let time_ms = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    Some(TournamentEngine::new(
        name,
        match_engine_config(depth, time_ms, 1, None),
    ))
}

// ── Debug & research commands ──────────────────────────────────
fn debug_position(board: &Board) {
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
fn debug_move(board: &Board, token: &str, depth: u32, opt: &Options) {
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
fn debug_eval(board: &Board) {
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
fn debug_nnue(board: &Board) {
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
fn debug_search(board: &mut Board, depth: u32, opt: &mut Options) {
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
fn hex16(hash: &[u8; 32]) -> String {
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
fn bench_search(max_depth: u32) {
    taikyokushogi::bench::run_with(max_depth, |line| println!("{line}"));
}

fn status(board: &Board, opt: &Options) {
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
fn debug_runtime() {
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

/// `position <tsfen>` / `position startpos [moves <mv>...]` — mirrors the USI
/// command, including a move suffix. The session history is replaced by the
/// moves actually played from the loaded position.
fn load_position_command(
    spec: &str,
    board: &mut Board,
    hist: &mut Vec<String>,
) -> Result<(), String> {
    let spec = spec.trim();
    let (pos, moves) = match spec.find(" moves ") {
        Some(i) => (&spec[..i], Some(&spec[i + " moves ".len()..])),
        None => (spec, None),
    };
    let tsfen = pos.trim().strip_prefix("tsfen ").unwrap_or(pos.trim());
    let mut loaded = if tsfen.is_empty() || tsfen.eq_ignore_ascii_case("startpos") {
        Board::initial()
    } else {
        Board::from_tsfen(tsfen)?
    };
    let mut played = Vec::new();
    if let Some(list) = moves {
        for token in list.split_whitespace() {
            let mv = parse_move(&loaded, token)
                .map_err(|e| format!("after `{}`: {e}", played.join(" ")))?;
            played.push(move_name(&mv));
            loaded.apply(&mv);
        }
    }
    *board = loaded;
    *hist = played;
    Ok(())
}

/// `piece <abbrev>` — one row from the public piece database.
fn cmd_piece(abbrev: &str) {
    let Some(p) = taikyokushogi::piece_info(abbrev) else {
        println!("unknown piece `{abbrev}` — run `pieces [filter]` to list them");
        return;
    };
    println!("{} — {}", p.abbrev, p.name);
    println!("  value:       {}", p.value);
    println!("  promotes to: {}", p.promotes_to.unwrap_or("-"));
    println!(
        "  movement:    {} slide direction(s), {} jump destination(s), area {}",
        p.slide_directions, p.jump_destinations, p.area_steps
    );
    let mut flags = Vec::new();
    if p.flags.has_hook() {
        flags.push("hook");
    }
    if p.flags.has_range_capture() {
        flags.push("range-capture");
    }
    if p.flags.has_igui() {
        flags.push("igui");
    }
    if p.flags.is_royal() {
        flags.push("royal");
    }
    println!(
        "  flags:       {}",
        if flags.is_empty() {
            "-".to_string()
        } else {
            flags.join(", ")
        }
    );
    if let Some(betza) = p.betza {
        println!("  betza:       {betza}");
    }
}

/// `pieces [filter]` — the 301 defined piece types (base + promoted).
fn cmd_pieces(filter: &str) {
    let filter = filter.to_ascii_lowercase();
    let mut shown = 0usize;
    for p in taikyokushogi::all_pieces() {
        let haystack = format!("{} {}", p.abbrev, p.name).to_ascii_lowercase();
        if !filter.is_empty() && !haystack.contains(&filter) {
            continue;
        }
        println!(
            "{:>4}  {:<38} value {:>6}  -> {}",
            p.abbrev,
            p.name,
            p.value,
            p.promotes_to.unwrap_or("-")
        );
        shown += 1;
    }
    println!(
        "{shown} piece type(s){}",
        if filter.is_empty() {
            String::new()
        } else {
            format!(" matching `{filter}`")
        }
    );
}

#[cfg(test)]
fn execute(line: &str, board: &mut Board, opt: &mut Options, hist: &mut Vec<String>) -> bool {
    execute_named(line, board, opt, hist, "taikyokushogi-cli")
}

fn execute_named(
    line: &str,
    board: &mut Board,
    opt: &mut Options,
    hist: &mut Vec<String>,
    program_name: &str,
) -> bool {
    let line = line.trim();
    if line.is_empty() {
        return true;
    }
    let mut tokens = line.split_whitespace();
    let cmd = tokens.next().unwrap_or("").to_ascii_lowercase();
    let rest: Vec<&str> = tokens.collect();
    match cmd.as_str() {
        "help" | "?" => {
            print_help();
        }
        "version" => {
            println!("{program_name} version {}", env!("CARGO_PKG_VERSION"));
        }
        "compiler" => {
            println!("{}", taikyokushogi::compiler_info());
        }
        "export_net" => {
            let path = rest.join(" ");
            if path.is_empty() {
                println!("usage: export_net <output.tkn>");
            } else {
                let net = board.network().cloned().or_else(|| opt.net.clone());
                match net {
                    Some(net) => match net.save(&path) {
                        Ok(()) => println!("wrote {path} (raw TKN1 v2)"),
                        Err(e) => println!("cannot export network: {e}"),
                    },
                    None => println!("no network attached (start with --net PATH)"),
                }
            }
        }
        "quit" | "exit" => {
            return false;
        }
        "new" | "startpos" | "usinewgame" => {
            *board = Board::initial();
            opt.sync_network(board);
            opt.searcher.clear();
            hist.clear();
            println!("new game");
        }
        "position" => match load_position_command(&rest.join(" "), board, hist) {
            Ok(()) => {
                opt.sync_network(board);
                println!(
                    "position loaded{}{}",
                    if hist.is_empty() {
                        String::new()
                    } else {
                        format!(" ({} moves)", hist.len())
                    },
                    if opt.net.is_some() {
                        " — network attached"
                    } else {
                        ""
                    }
                );
            }
            Err(e) => println!("error: {e}"),
        },
        "board" | "d" | "display" => {
            println!("{}", board.display());
        }
        "status" => {
            status(board, opt);
        }
        "legal" => {
            let moves = board.legal_moves();
            let filtered: Vec<_> = match rest.first() {
                Some(sq) => {
                    if let Some((row, col)) = parse_square(sq) {
                        moves
                            .iter()
                            .filter(|m| {
                                let r = m.raw();
                                (r.from_sq as usize / 36, r.from_sq as usize % 36) == (row, col)
                            })
                            .collect()
                    } else {
                        println!("error: bad square `{sq}`");
                        return true;
                    }
                }
                None => moves.iter().collect(),
            };
            if filtered.is_empty() {
                println!("no legal moves");
            }
            for (i, m) in filtered.iter().enumerate() {
                let r = m.raw();
                let mut extra = String::new();
                if let Some(cap) = m.captured() {
                    let _ = write!(extra, " x{cap}");
                }
                if r.mid_piece != 0 {
                    let _ = write!(
                        extra,
                        " +mid{}",
                        taikyokushogi::piece_info_by_id(r.mid_piece).abbrev
                    );
                }
                if r.range_cap && r.caps_value != 0 {
                    let _ = write!(extra, " rc({})", r.caps_value);
                }
                if r.is_igui {
                    extra.push_str(" igui");
                }
                println!("{:>4}: {}{}", i, move_name(m), extra);
            }
        }
        "move" => {
            if rest.is_empty() {
                println!("error: usage `move f19f20`");
                return true;
            }
            match parse_move(board, &rest.join(" ")) {
                Ok(m) => {
                    let name = move_name(&m);
                    board.apply(&m);
                    hist.push(name);
                    println!("played {}", hist.last().map_or("", String::as_str));
                    check_terminal(board);
                    if board.game_result().is_none() {
                        if let Some(em) = engine_turn(board, opt) {
                            hist.push(em);
                        }
                        check_terminal(board);
                    }
                }
                Err(e) => println!("error: {e}"),
            }
        }
        "undo" => {
            let n: usize = rest
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(1)
                .max(1);
            let mut undone = 0;
            for _ in 0..n {
                if !board.undo() {
                    break;
                }
                hist.pop();
                undone += 1;
            }
            if undone == 0 {
                println!("nothing to undo");
            } else {
                println!("undone {undone} ply(s)");
            }
        }
        "fen" | "tsfen" => {
            println!("{}", board.to_tsfen());
        }
        "hint" => {
            let d = opt.depth;
            let t = opt.movetime;
            let th = opt.threads;
            cmd_go(board, opt, d, t, th);
        }
        "history" | "moves" => {
            if hist.is_empty() {
                println!("no moves played yet");
            } else {
                for (i, mv) in hist.iter().enumerate() {
                    if i % 2 == 0 {
                        print!("{:>3}. {}", i / 2 + 1, mv);
                    } else {
                        print!(" {mv}");
                    }
                    if i % 2 == 1 || i + 1 == hist.len() {
                        println!();
                    }
                }
            }
        }
        "save" => match rest.first() {
            Some(p) => match save_game(p, board, hist) {
                Ok(()) => println!("saved to {p}"),
                Err(e) => println!("error: {e}"),
            },
            None => println!("error: usage `save <file.json>`"),
        },
        "load" => match rest.first() {
            Some(p) => match load_game(p, board, hist) {
                Ok(()) => {
                    opt.sync_network(board);
                    println!("loaded {} ({} moves)", p, hist.len());
                }
                Err(e) => println!("error: {e}"),
            },
            None => println!("error: usage `load <file.json>`"),
        },
        "selfplay" => {
            // selfplay [games] [depth] [maxplies] [movetime] [threadsA N] [threadsB N] [netA F] [netB F]
            let split = keyword_start(&rest);
            let positional = &rest[..split];
            let kw = parse_match_keywords(&rest[split..]);
            let games: usize = positional.first().and_then(|s| s.parse().ok()).unwrap_or(2);
            let depth: u32 = positional
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(opt.depth);
            let max_plies: u32 = kw
                .max_plies
                .or_else(|| positional.get(2).and_then(|s| s.parse().ok()))
                .unwrap_or(500);
            let movetime: u64 = kw
                .movetime
                .or_else(|| positional.get(3).and_then(|s| s.parse().ok()))
                .unwrap_or(opt.movetime);
            let movetime_a = kw.movetime_a.or(kw.movetime).unwrap_or(movetime);
            let movetime_b = kw.movetime_b.or(kw.movetime).unwrap_or(movetime);
            let net_a = load_match_net("side A", kw.net_a.as_deref());
            let net_b = load_match_net("side B", kw.net_b.as_deref());
            let cfg = MatchConfig {
                games,
                a: match_engine_config(depth, movetime_a, kw.threads_a, net_a),
                b: match_engine_config(depth, movetime_b, kw.threads_b, net_b),
                max_plies,
                opening_plies: kw.opening.unwrap_or(0),
                opening_seed: kw.seed.unwrap_or(0x9E37_79B9_7F4A_7C15),
                on_game: Some(print_game_result),
            };
            let r = elo::run_match(&cfg);
            r.print();
        }
        "match" => {
            // match <games> <depthA> <depthB> [movetime MS] [maxplies N] [threadsA N] [threadsB N] [open K] [seed S]
            //                   [netA FILE] [netB FILE] [movetimeA MS] [movetimeB MS]
            if rest.len() < 3 {
                println!(
                    "error: usage `match <games> <depthA> <depthB> [movetime MS] [maxplies N] [threadsA N] [threadsB N] [open K] [seed S] [netA FILE] [netB FILE]`"
                );
                return true;
            }
            let games: usize = rest[0].parse().unwrap_or(10);
            let da: u32 = rest[1].parse().unwrap_or(2);
            let db: u32 = rest[2].parse().unwrap_or(3);
            let kw = parse_match_keywords(&rest[3..]);
            let movetime = kw.movetime.unwrap_or(0);
            let movetime_a = kw.movetime_a.unwrap_or(movetime);
            let movetime_b = kw.movetime_b.unwrap_or(movetime);
            let max_plies = kw.max_plies.unwrap_or(500);
            let net_a = load_match_net("side A", kw.net_a.as_deref());
            let net_b = load_match_net("side B", kw.net_b.as_deref());
            println!(
                "match: {} games — A depth {} ({} threads, {}ms, {}) vs B depth {} ({} threads, {}ms, {}) (max plies {}{}, seed {})",
                games,
                da,
                kw.threads_a,
                movetime_a,
                net_label(kw.net_a.as_deref()),
                db,
                kw.threads_b,
                movetime_b,
                net_label(kw.net_b.as_deref()),
                max_plies,
                if let Some(opening) = kw.opening {
                    format!(", {opening} random opening plies")
                } else {
                    String::new()
                },
                kw.seed.unwrap_or(0x9E37_79B9_7F4A_7C15)
            );
            let cfg = MatchConfig {
                games,
                a: match_engine_config(da, movetime_a, kw.threads_a, net_a),
                b: match_engine_config(db, movetime_b, kw.threads_b, net_b),
                max_plies,
                opening_plies: kw.opening.unwrap_or(0),
                opening_seed: kw.seed.unwrap_or(0x9E37_79B9_7F4A_7C15),
                on_game: Some(print_game_result),
            };
            let r = elo::run_match(&cfg);
            r.print();
        }
        "sprt" => {
            // sprt <elo0> <elo1> [games] [depthA] [depthB] [movetime MS] [threadsA N] [threadsB N] [open K] [seed S]
            let split = keyword_start(&rest);
            let positional = &rest[..split];
            let kw = parse_match_keywords(&rest[split..]);
            let elo0: f64 = positional
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.0);
            let elo1: f64 = positional
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(10.0);
            let games: usize = positional.get(2).and_then(|s| s.parse().ok()).unwrap_or(50);
            let da: u32 = positional.get(3).and_then(|s| s.parse().ok()).unwrap_or(2);
            let db: u32 = positional.get(4).and_then(|s| s.parse().ok()).unwrap_or(3);
            let movetime: u64 = kw
                .movetime
                .or_else(|| positional.get(5).and_then(|s| s.parse().ok()))
                .unwrap_or(0);
            let movetime_a = kw.movetime_a.unwrap_or(movetime);
            let movetime_b = kw.movetime_b.unwrap_or(movetime);
            let max_plies = kw.max_plies.unwrap_or(500);
            let net_a = load_match_net("side A", kw.net_a.as_deref());
            let net_b = load_match_net("side B", kw.net_b.as_deref());
            println!(
                "SPRT: H0 ≤ {:+.0} vs H1 ≥ {:+.0}, max {} games (A depth {} {} threads {}ms {}, B depth {} {} threads {}ms {}, {} random opening plies)",
                elo0,
                elo1,
                games,
                da,
                kw.threads_a,
                movetime_a,
                net_label(kw.net_a.as_deref()),
                db,
                kw.threads_b,
                movetime_b,
                net_label(kw.net_b.as_deref()),
                kw.opening.unwrap_or(0)
            );
            let cfg = MatchConfig {
                games,
                a: match_engine_config(da, movetime_a, kw.threads_a, net_a),
                b: match_engine_config(db, movetime_b, kw.threads_b, net_b),
                max_plies,
                opening_plies: kw.opening.unwrap_or(0),
                opening_seed: kw.seed.unwrap_or(0x9E37_79B9_7F4A_7C15),
                on_game: Some(print_game_result),
            };
            let sprt = Sprt {
                elo0,
                elo1,
                alpha: 0.05,
                beta: 0.05,
            };
            let r = elo::run_sprt(&cfg, &sprt);
            r.print();
        }
        "tournament" => {
            // tournament <name:depth[:movetime_ms]> ... [games N] [rounds N]
            //            [maxplies N] [open K] [seed S] [gauntlet]
            let mut cfg = TournamentConfig::default();
            let mut i = 0;
            while i < rest.len() {
                let tok = rest[i];
                if tok.contains(':') {
                    if let Some(engine) = parse_tournament_engine(tok) {
                        cfg.engines.push(engine);
                    } else {
                        println!("error: bad engine `{tok}` (expected name:depth[:movetime_ms])");
                        return true;
                    }
                    i += 1;
                    continue;
                }
                let value = rest.get(i + 1).copied();
                match tok.to_ascii_lowercase().as_str() {
                    "games" => {
                        cfg.games_per_pair = value.and_then(|v| v.parse().ok()).unwrap_or(2);
                        i += 2;
                    }
                    "rounds" => {
                        cfg.rounds = value.and_then(|v| v.parse().ok()).unwrap_or(1);
                        i += 2;
                    }
                    "maxplies" => {
                        cfg.max_plies = value.and_then(|v| v.parse().ok()).unwrap_or(500);
                        i += 2;
                    }
                    "open" => {
                        cfg.opening_plies = value.and_then(|v| v.parse().ok()).unwrap_or(0);
                        i += 2;
                    }
                    "seed" => {
                        cfg.opening_seed = value
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0x9E37_79B9_7F4A_7C15);
                        i += 2;
                    }
                    "gauntlet" => {
                        cfg.gauntlet = true;
                        i += 1;
                    }
                    other => {
                        println!("warning: ignored `{other}`");
                        i += 1;
                    }
                }
            }
            if cfg.engines.len() < 2 {
                println!(
                    "error: usage `tournament <name:depth[:ms]> <name:depth[:ms]> ... [games N] [rounds N] [maxplies N] [open K] [seed S] [gauntlet]`"
                );
                return true;
            }
            println!(
                "tournament: {} engines, {} per pair x {} round(s), max plies {}{}",
                cfg.engines.len(),
                cfg.games_per_pair,
                cfg.rounds,
                cfg.max_plies,
                if cfg.gauntlet {
                    ", gauntlet"
                } else {
                    ", round-robin"
                }
            );
            let r = elo::run_tournament(&cfg);
            r.print();
        }
        "about" => {
            println!("{}", taikyokushogi::compiler_info());
            println!(
                "board: 36x36 (1296 squares), 804 pieces, {} piece types",
                taikyokushogi::num_piece_types()
            );
            println!(
                "simd: NNUE/occupancy dispatch = {} (runtime-detected; other code uses the build target)",
                taikyokushogi::nnue::simd_backend()
            );
            println!(
                "evaluator: {} (setoption net <path|none>){}{}",
                if opt.net.is_some() {
                    "NNUE"
                } else {
                    "hand-crafted"
                },
                if opt.net_path.is_some() { " — " } else { "" },
                opt.net_path.as_deref().unwrap_or("")
            );
            println!(
                "search: threads {}..={} (current {}, setoption threads <N>), hash {}MiB (setoption hash <MiB>)",
                taikyokushogi::search::DEFAULT_THREADS,
                taikyokushogi::search::MAX_THREADS,
                opt.threads,
                opt.searcher.hash_mb()
            );
            println!(
                "techniques: {} (setoption config production|minimal|classic; see --help for --no-*)",
                if opt.cfg == SearchConfig::production() {
                    "production (all on)"
                } else if opt.cfg == SearchConfig::minimal() {
                    "minimal (plain alpha-beta)"
                } else if opt.cfg == SearchConfig::classic() {
                    "classic"
                } else {
                    "custom"
                }
            );
        }
        "go" => {
            // Inline overrides, Stockfish-like:
            //   go depth 5 | movetime 1000 | nodes 50000 | threads 4 | multipv 5
            //   go searchmoves <mv>...      (or `moves <mv>...`)
            let mut d = opt.depth;
            let mut t = opt.movetime;
            let mut th = opt.threads;
            let mut nodes = 0u64;
            let mut multipv = 0usize;
            let mut allowed: Vec<Move> = Vec::new();
            let mut args = rest.iter();
            while let Some(raw) = args.next() {
                match raw.to_ascii_lowercase().as_str() {
                    "depth" => d = args.next().and_then(|v| v.parse().ok()).unwrap_or(d),
                    "movetime" | "time" => {
                        t = args.next().and_then(|v| v.parse().ok()).unwrap_or(t);
                    }
                    "nodes" => {
                        nodes = args.next().and_then(|v| v.parse().ok()).unwrap_or(nodes);
                    }
                    "threads" => {
                        th = args
                            .next()
                            .and_then(|v| v.parse::<usize>().ok())
                            .unwrap_or(th)
                            .clamp(1, taikyokushogi::search::MAX_THREADS);
                    }
                    "multipv" => {
                        multipv = args.next().and_then(|v| v.parse().ok()).unwrap_or(5).max(1);
                    }
                    "searchmoves" | "moves" => {
                        for token in args.by_ref() {
                            match parse_move(board, token) {
                                Ok(m) => allowed.push(m),
                                Err(e) => println!("warning: ignoring searchmove `{token}`: {e}"),
                            }
                        }
                        if allowed.is_empty() {
                            println!("error: `searchmoves` needs at least one legal move");
                            return true;
                        }
                    }
                    _ => {
                        // Bare move tokens after `go` are treated as root moves
                        // too, so `go f19f20` works like `go searchmoves f19f20`.
                        // Parse the original token: lowercasing it would lose the
                        // upper-case file letters (columns 27..=36 are `A`..=`J`).
                        match parse_move(board, raw) {
                            Ok(m) => allowed.push(m),
                            Err(_) => println!("warning: ignored `{raw}`"),
                        }
                    }
                }
            }
            if !allowed.is_empty() {
                opt.searcher.set_root_moves(&allowed);
            }
            opt.searcher.set_node_limit(nodes);
            let r = cmd_go(board, opt, d, t, th);
            opt.searcher.set_node_limit(0);
            let _ = r;
            if multipv > 0 {
                print_root_candidates(opt, multipv);
            }
        }
        "root" | "candidates" | "pv" => {
            let n: usize = rest
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5)
                .max(1);
            print_root_candidates(opt, n);
        }
        "analysis" | "analyze" => {
            let n: usize = rest
                .first()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5)
                .max(1);
            let d = opt.depth;
            let t = opt.movetime;
            let th = opt.threads;
            let r = cmd_go(board, opt, d, t, th);
            let _ = r;
            print_root_candidates(opt, n);
        }
        "play" => {
            opt.engine_side = match rest.first().map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("black" | "b") => EngineSide::Black,
                Some("white" | "w") => EngineSide::White,
                Some("both") => EngineSide::Both,
                _ => {
                    println!("error: `play black|white|both`");
                    return true;
                }
            };
            println!("engine takes: {:?}", opt.engine_side);
            if let Some(em) = engine_turn(board, opt) {
                hist.push(em);
            }
            check_terminal(board);
        }
        "stop" => {
            opt.engine_side = EngineSide::None;
            println!("engine stopped");
        }
        "eval" => {
            opt.sync_network(board);
            println!("eval = {}", board.evaluate());
        }
        "simd" => debug_runtime(),
        "debug" => {
            // debug analyze [depth] | position | eval | nnue | search [depth]
            // | move <move> [depth] | runtime
            match rest
                .first()
                .copied()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "eval" => debug_eval(board),
                "nnue" => debug_nnue(board),
                "search" => {
                    let d = rest
                        .get(1)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(opt.depth)
                        .min(8);
                    debug_search(board, d, opt);
                }
                "position" => debug_position(board),
                "analyze" => {
                    let d = rest
                        .get(1)
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(opt.depth)
                        .clamp(1, 8);
                    debug_position(board);
                    debug_eval(board);
                    if board.network().is_some() {
                        debug_nnue(board);
                    }
                    debug_search(board, d, opt);
                }
                "move" => match rest.get(1) {
                    Some(token) => {
                        let d = rest
                            .get(2)
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(opt.depth)
                            .clamp(1, 8);
                        debug_move(board, token, d, opt);
                    }
                    None => println!("error: usage `debug move <move> [depth]`"),
                },
                "runtime" => debug_runtime(),
                other => println!(
                    "error: `debug analyze [depth]` | `debug position` | `debug eval` | `debug nnue` | `debug search [depth]` | `debug move <move> [depth]` | `debug runtime` (got `{other}`)"
                ),
            }
        }
        "perft" => match rest.first().map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("divide") => {
                let depth = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(2);
                run_perft_divide(board, depth);
            }
            Some("total") | None => {
                let depth = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(2);
                run_perft(board, depth);
            }
            Some(_) => {
                let depth = rest.first().and_then(|s| s.parse().ok()).unwrap_or(2);
                run_perft(board, depth);
            }
        },
        "piece" | "piece-info" => match rest.first() {
            Some(abbrev) => cmd_piece(abbrev),
            None => println!("error: usage `piece <abbrev>` (e.g. `piece K`)"),
        },
        "pieces" => cmd_pieces(&rest.join(" ")),
        "piece-features" => {
            // Read-only movement-derived metadata (no code generation, no
            // change to the hard-coded piece table or movegen).
            print!("{}", taikyokushogi::piece_features::json_metadata());
        }
        "hashfull" | "tt" => {
            let full = opt.searcher.hashfull();
            println!(
                "hash {}MiB, hashfull {full}‰ (≈{:.1}% of slots in use)",
                opt.searcher.hash_mb(),
                f64::from(full) / 10.0
            );
        }
        "clear" | "clear-hash" => {
            opt.searcher.clear();
            println!("search tables cleared (TT, killers, history, root cache)");
        }
        "preset" | "config" => {
            let name = rest
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            match name.as_str() {
                "production" | "prod" => {
                    opt.set_config(SearchConfig::production());
                    println!("search preset = production (all techniques on)");
                }
                "minimal" => {
                    opt.set_config(SearchConfig::minimal());
                    println!("search preset = minimal (plain alpha-beta)");
                }
                "classic" => {
                    opt.set_config(SearchConfig::classic());
                    println!("search preset = classic");
                }
                _ => println!("error: `preset production|minimal|classic`"),
            }
        }
        "bench" => {
            const ITERS: usize = 50;
            if rest.first().is_some_and(|s| *s == "search") {
                bench_search(rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(4).min(8));
                return true;
            }
            let t = std::time::Instant::now();
            for _ in 0..ITERS {
                let _ = board.legal_moves();
            }
            let mg = t.elapsed().as_micros() / u128::try_from(ITERS).unwrap_or(1);
            let t = std::time::Instant::now();
            for _ in 0..ITERS {
                let _ = board.evaluate();
            }
            let ev = t.elapsed().as_micros() / u128::try_from(ITERS).unwrap_or(1);
            let t = std::time::Instant::now();
            for _ in 0..ITERS {
                let m = board.legal_moves().into_iter().next();
                if let Some(m) = m {
                    board.apply(&m);
                    board.undo();
                }
            }
            let au = t.elapsed().as_micros() / u128::try_from(ITERS).unwrap_or(1);
            println!("movegen {mg}us  eval {ev}us  apply+undo {au}us  ({ITERS} iters each)");
        }
        "setoption" => {
            if rest.len() < 2 {
                println!(
                    "error: `setoption depth <N>` | `setoption movetime <MS>` | `setoption threads <N>` | `setoption hash <MiB>` | `setoption net <path|none>` | `setoption config <production|minimal|classic>`"
                );
                return true;
            }
            let key = rest[0].to_ascii_lowercase();
            let val = rest[1..].join(" ");
            let val_lower = val.to_ascii_lowercase();
            match key.as_str() {
                "depth" => match val_lower.parse() {
                    Ok(d) => {
                        opt.depth = d;
                        println!("depth = {d}");
                    }
                    Err(_) => println!("error: bad depth"),
                },
                "movetime" => match val_lower.parse() {
                    Ok(t) => {
                        opt.movetime = t;
                        println!("movetime = {t}ms");
                    }
                    Err(_) => println!("error: bad movetime"),
                },
                "threads" => match val_lower.parse::<usize>() {
                    Ok(n) if n >= 1 => {
                        let capped = n.min(taikyokushogi::search::MAX_THREADS);
                        if capped != n {
                            println!("warning: threads capped at {capped}");
                        }
                        opt.threads = capped;
                        println!("threads = {}", opt.threads);
                    }
                    Ok(_) => println!("error: threads must be >= 1"),
                    Err(_) => println!("error: bad threads"),
                },
                "hash" => match val_lower.parse::<usize>() {
                    Ok(mb) => {
                        let actual = opt.set_hash_mb(mb);
                        println!("hash = {actual}MiB");
                    }
                    Err(_) => println!("error: bad hash size"),
                },
                "net" => {
                    // Keep the original spelling of the path (case matters).
                    match opt.set_network(board, &val) {
                        Ok(()) => {
                            if opt.net.is_some() {
                                println!("net = {val}");
                            } else {
                                println!("net = none (hand-crafted evaluator)");
                            }
                        }
                        Err(e) => println!("error: cannot load `{val}`: {e}"),
                    }
                }
                "config" | "preset" => match val_lower.as_str() {
                    "production" | "prod" => {
                        opt.set_config(SearchConfig::production());
                        println!("search preset = production (all techniques on)");
                    }
                    "minimal" => {
                        opt.set_config(SearchConfig::minimal());
                        println!("search preset = minimal (plain alpha-beta)");
                    }
                    "classic" => {
                        opt.set_config(SearchConfig::classic());
                        println!("search preset = classic");
                    }
                    _ => println!("error: `setoption config production|minimal|classic`"),
                },
                other => println!("error: unknown option `{other}`"),
            }
        }
        _ => println!("unknown command `{cmd}` — try `help`"),
    }
    true
}

fn print_help() {
    println!(
        "Commands:
  help | ?                    this help
  new | startpos              initial position (new game)
  position <tsfen> [moves ...]
                              load TSFEN (or `startpos`) and optional moves
  board | d | display         print board
  status                      side, material, counters, hash, result
  legal [<square>]            legal moves (optionally from a square)
  move <move>                 apply move (f19f20, f19-f20, f19f20+, c5=c5, 19,17-20,17)
  undo [N]                    undo the last N plies (default 1)
  fen | tsfen                 print current TSFEN
  history | moves             session move list
  go [depth N | movetime MS | threads N | multipv N]
     [searchmoves <mv>...]    search and show best move (does not apply it)
  root [N]                    best root candidates from the last search
  analysis [N]                search, then show the top N root candidates
  hint                        same as `go`
  play <black|white|both>     engine plays that side after your moves
  stop                        engine stops playing
  eval                        static evaluation (active backend)
  perft <N>                   node count from current position
  perft divide <N>            per-root-move breakdown (Stockfish style)
  piece <abbrev>              piece data (value, promotion, movement, flags)
  pieces [filter]             list the 301 piece types (base + promoted)
  piece-features              JSON movement metadata for every piece
  bench                       micro-benchmark (movegen/eval/apply+undo)
  bench search [D]            deterministic Stockfish-style bench (nodes + hash)
  debug eval                  classical eval breakdown (and NNUE if network loaded)
  debug nnue                  NNUE forward pass breakdown (bucket, acc, PSQT, parity)
  debug position              position counters, material, move classes and TSFEN
  debug move <move> [D]       inspect a move and search its resulting position
  debug search [D]            deepening trace plus top root candidates
  debug analyze [D]           position + eval + NNUE + search report
  debug runtime                build, target and detected CPU/SIMD facts
  simd                         short CPU/SIMD dispatch diagnostic
  hashfull | tt               transposition-table size and occupancy
  clear | clear-hash          reset TT, killers, history and root cache
  preset <name>               switch search config: production|minimal|classic
  save <file.json>            save game (TSFEN + moves, JSON)
  load <file.json>            load a saved game
  selfplay [G D PLIES MS] [threadsA N] [threadsB N] [netA F] [netB F]
                              engine vs engine games (SMP threads per side)
  match <G> <dA> <dB> [movetime MS] [maxplies N] [threadsA N] [threadsB N]
                              [open K] [seed S] [netA F] [netB F]
                              [movetimeA MS] [movetimeB MS]
                              match between 2 configs + ELO estimate
  sprt <elo0> <elo1> [G] [dA] [dB] [MS] [threadsA N] [threadsB N]
                              [open K] [seed S] [netA F] [netB F]
                              SPRT test between 2 configs
  tournament <name:depth[:ms]> ... [games N] [rounds N] [maxplies N]
                              [open K] [seed S] [gauntlet]
                              round-robin (or gauntlet) tournament + standings
  setoption depth <N>         engine depth (default 3)
  setoption movetime <MS>     time budget per move (0 = no limit)
  setoption threads <N>       Lazy SMP threads (1..=64, default 1)
  setoption hash <MiB>        transposition table size
  setoption net <path|none>   load NNUE network (or revert to classical evaluator)
  setoption config <name>     production|minimal|classic search preset
  compiler                    build banner (version, commit, date, rustc, target)
  export_net <file.tkn>       save attached NNUE network as TKN1 raw (requires --net)
  about                       engine version, build and configuration
  version                     short version line
  quit | exit                 exit

Coordinates: files a-z (cols 1-26) and A-J (27-36); rank+1 from top (rank 0 = row 1).
Notation matches TSFEN row order. Suffix '+' promotes. `TAIKYOKU_NET` sets the
default network, exactly as in the server and USI front-end."
    );
}

pub fn run_with_args(raw_args: &[String], program_name: &str) {
    let args = match parse_args(raw_args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("error: {e}\n");
            eprintln!("{}", usage(program_name));
            std::process::exit(2);
        }
    };
    if args.flags.has(CliFlags::HELP) {
        println!("{}", usage(program_name));
        return;
    }
    if args.flags.has(CliFlags::VERSION) {
        println!("{program_name} version {}", taikyokushogi::VERSION);
        return;
    }

    let mut board = Board::initial();

    // Build SearchConfig: pick the requested preset (production by default),
    // then disable any technique the user explicitly turned off.
    let mut cfg = match args.config.as_deref() {
        Some("minimal") => SearchConfig::minimal(),
        Some("classic") => SearchConfig::classic(),
        _ => SearchConfig::production(),
    };
    if args.no_razoring.unwrap_or(false) {
        cfg.set_razoring(false);
    }
    if args.no_rfp.unwrap_or(false) {
        cfg.set_reverse_futility(false);
    }
    if args.no_futility.unwrap_or(false) {
        cfg.set_futility(false);
    }
    if args.no_null_move.unwrap_or(false) {
        cfg.set_null_move_pruning(false);
    }
    if args.no_static_eval_prune.unwrap_or(false) {
        cfg.set_static_eval_prune(false);
    }
    if args.no_tt.unwrap_or(false) {
        cfg.set_transposition_table(false);
    }
    if args.no_killers.unwrap_or(false) {
        cfg.set_killer_moves(false);
    }
    if args.no_history.unwrap_or(false) {
        cfg.set_history_heuristic(false);
    }
    if args.no_counter.unwrap_or(false) {
        cfg.set_counter_moves(false);
    }
    if args.no_iid.unwrap_or(false) {
        cfg.set_internal_iterative_deepening(false);
    }
    if args.no_lmr.unwrap_or(false) {
        cfg.set_late_move_reductions(false);
    }
    if args.no_lmp.unwrap_or(false) {
        cfg.set_late_move_pruning(false);
    }
    if args.no_beam.unwrap_or(false) {
        cfg.set_capture_beam(false);
    }
    if args.no_hash_ext.unwrap_or(false) {
        cfg.set_hash_move_extension(false);
    }
    if args.no_quiescence.unwrap_or(false) {
        cfg.set_quiescence(false);
    }

    let mut opt = Options::with_config(cfg);
    let mut hist: Vec<String> = Vec::new();

    if let Some(mb) = args.hash_mb {
        println!("hash = {}MiB", opt.set_hash_mb(mb));
    }
    // `--net` wins; otherwise honor TAIKYOKU_NET like the server and USI do.
    let net_path = args
        .net
        .clone()
        .or_else(|| std::env::var("TAIKYOKU_NET").ok())
        .filter(|p| !p.trim().is_empty());
    if let Some(path) = net_path {
        if path.eq_ignore_ascii_case("none") {
            opt.net = None;
            opt.net_path = None;
        } else {
            match taikyokushogi::Network::load(&path) {
                Ok(n) => {
                    opt.net = Some(Arc::new(n));
                    opt.net_path = Some(path);
                }
                Err(e) => {
                    eprintln!("error: cannot load network `{path}`: {e}");
                    std::process::exit(2);
                }
            }
        }
    }
    if let Some(d) = args.depth {
        opt.depth = d;
    }
    if let Some(t) = args.movetime {
        opt.movetime = t;
    }
    if let Some(n) = args.threads {
        let capped = n.min(taikyokushogi::search::MAX_THREADS);
        if capped != n {
            eprintln!("warning: threads capped at {capped}");
        }
        opt.threads = capped;
    }
    if let Some(pos) = &args.position {
        if pos.eq_ignore_ascii_case("startpos") {
            board = Board::initial();
        } else {
            match Board::from_tsfen(pos) {
                Ok(b) => board = b,
                Err(e) => {
                    eprintln!("error: bad position: {e}");
                    std::process::exit(2);
                }
            }
        }
    }
    opt.sync_network(&mut board);

    // Traditional command line: remaining tokens joined as one command line
    // (`&&` chains commands) — exactly the pre-flags behaviour.
    let mut ran_command = false;
    if !args.commands.is_empty() {
        ran_command = true;
        for line in args.commands.join(" ").split("&&") {
            if !execute_named(line, &mut board, &mut opt, &mut hist, program_name) {
                return;
            }
        }
    }

    if let Some(n) = args.perft {
        run_perft(&mut board, n);
        return;
    }
    if args.flags.has(CliFlags::GO) {
        let d = opt.depth;
        let t = opt.movetime;
        let th = opt.threads;
        cmd_go(&mut board, &mut opt, d, t, th);
        return;
    }
    if ran_command {
        return;
    }

    println!("{program_name} — `help` for commands.");
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        match line {
            Ok(l) => {
                if !execute_named(&l, &mut board, &mut opt, &mut hist, program_name) {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = std::io::stdout().flush();
}
// ── Command-line arguments (scripting / non-interactive use) ────
#[derive(Debug, Default, PartialEq, Clone, Copy)]
struct CliFlags(u8);
impl CliFlags {
    const VERSION: u8 = 1 << 0;
    const GO: u8 = 1 << 1;
    const HELP: u8 = 1 << 2;
    fn has(self, bit: u8) -> bool {
        self.0 & bit != 0
    }
    fn set(&mut self, bit: u8) {
        self.0 |= bit;
    }
}

/// Parsed argv. Kept out of `main` so the flag grammar is unit-testable.
#[derive(Debug, Default, PartialEq)]
struct CliArgs {
    depth: Option<u32>,
    movetime: Option<u64>,
    threads: Option<usize>,
    hash_mb: Option<usize>,
    /// NNUE network file (`--net PATH`), raw `.tkn` or zstd-compressed `.tkn.zst`.
    net: Option<String>,
    position: Option<String>,
    /// Search presets: `production` (default), `minimal`, `classic`.
    config: Option<String>,
    flags: CliFlags,
    profile_depth: u32,
    profile_threads: usize,
    perft: Option<u32>,
    /// Technique toggles — `--no-<technique>` disables that technique.
    /// All start as `None` meaning "use the default (production) config";
    /// `Some(false)` means explicitly disabled.
    no_razoring: Option<bool>,
    no_rfp: Option<bool>,
    no_futility: Option<bool>,
    no_null_move: Option<bool>,
    no_static_eval_prune: Option<bool>,
    no_tt: Option<bool>,
    no_killers: Option<bool>,
    no_history: Option<bool>,
    no_counter: Option<bool>,
    no_iid: Option<bool>,
    no_lmr: Option<bool>,
    no_lmp: Option<bool>,
    no_beam: Option<bool>,
    no_hash_ext: Option<bool>,
    no_quiescence: Option<bool>,
    /// Remaining tokens: interactive commands, joined with spaces and
    /// `&&`-chained exactly like the pre-flags argv handling.
    commands: Vec<String>,
}

fn usage(program_name: &str) -> String {
    format!(
        "\
{program_name} — Taikyoku Shogi engine

USAGE:
    {program_name} [OPTIONS] [COMMANDS...]

OPTIONS:
    -d, --depth <N>        default search depth in plies (default 3)
    -t, --movetime <MS>    time budget per move in ms (0 = none)
    -j, --threads <N>      Lazy SMP workers, 1..=64 (default 1)
        --hash <MiB>       transposition table size in MiB
        --net <FILE>       NNUE network (raw .tkn or zstd-compressed .tkn.zst);
                           `TAIKYOKU_NET` provides the default, `none` disables
    -p, --position <TSFEN> start from this position (`startpos` = initial board;
                           quote a TSFEN so it arrives as one argument)
        --config <NAME>    search preset: production (default), minimal, classic
        --go               run one search, print `bestmove ...`, exit
        --perft <N>        print perft(N) for the position, exit
    -h, --help             show this help
    -V, --version          print engine version and exit

TECHNIQUE TOGGLES (ablation / testing — disable one or more):
        --no-razoring      disable razoring pruning
        --no-rfp           disable reverse futility pruning
        --no-futility      disable futility pruning
        --no-null-move     disable null-move pruning
        --no-static-eval-prune  disable static-eval pruning
        --no-tt            disable transposition table
        --no-killers       disable killer moves
        --no-history       disable butterfly history
        --no-counter       disable counter moves
        --no-iid           disable internal iterative deepening
        --no-lmr           disable late move reductions
        --no-lmp           disable late move pruning
        --no-beam          disable capture beam
        --no-hash-ext      disable hash-move extension
        --no-quiescence    disable quiescence search

    Example: {program_name} --no-tt --no-lmr --depth 3 --go
             (plain alpha-beta with move ordering only, depth 3)

COMMANDS:
    Remaining arguments are interactive commands; `&&` chains them:
        {program_name} --threads 4 \"position <tsfen>\" && go depth 6
    With no arguments the CLI reads commands from stdin (REPL).

    Inside the REPL: `position startpos moves <mv>...`, `go multipv 5`,
    `go searchmoves <mv>...`, `perft divide 2`, `piece K`, `pieces pawn`,
    `root 5`, `hashfull`, `clear`, `preset minimal`, and the debug/bench
    commands listed by `help`. See docs/CLI.md for the full reference."
    )
}

// ============================================================
// Tests — parsing helpers and command plumbing
// ============================================================

/// Parse the raw argv (without the program name). Unknown `-`/`--` tokens are
/// errors so typos do not silently fall through to the command interpreter;
/// bare tokens keep the old behaviour of being run as commands.
fn parse_args(args: &[String]) -> Result<CliArgs, String> {
    let mut out = CliArgs::default();
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].clone();
        // Consume the value token after a flag.
        let take_value = |i: &mut usize, flag: &str| -> Result<String, String> {
            *i += 1;
            args.get(*i)
                .cloned()
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match tok.as_str() {
            "--depth" | "-d" => {
                let v = take_value(&mut i, &tok)?;
                out.depth = Some(v.parse().map_err(|_| format!("bad depth `{v}`"))?);
            }
            "--movetime" | "--time" | "-t" => {
                let v = take_value(&mut i, &tok)?;
                out.movetime = Some(v.parse().map_err(|_| format!("bad movetime `{v}`"))?);
            }
            "--threads" | "-j" => {
                let v = take_value(&mut i, &tok)?;
                let n: usize = v.parse().map_err(|_| format!("bad thread count `{v}`"))?;
                if n == 0 {
                    return Err("`--threads` must be at least 1".to_string());
                }
                out.threads = Some(n);
            }
            "--net" => {
                out.net = Some(take_value(&mut i, &tok)?);
            }
            "--config" | "--preset" => {
                let v = take_value(&mut i, &tok)?;
                let v = v.to_ascii_lowercase();
                match v.as_str() {
                    "production" | "prod" | "minimal" | "classic" => out.config = Some(v),
                    _ => {
                        return Err(format!(
                            "bad search preset `{v}` (expected production|minimal|classic)"
                        ));
                    }
                }
            }
            "--minimal" => out.config = Some("minimal".to_string()),
            "--classic" => out.config = Some("classic".to_string()),
            "--hash" => {
                let v = take_value(&mut i, &tok)?;
                let mb: usize = v.parse().map_err(|_| format!("bad hash size `{v}`"))?;
                if mb == 0 {
                    return Err("`--hash` must be at least 1 MiB".to_string());
                }
                out.hash_mb = Some(mb);
            }
            // ── Technique toggles ──
            // `--no-<tech>` disables a search technique for testing/ablation.
            "--no-razoring" => out.no_razoring = Some(true),
            "--no-rfp" => out.no_rfp = Some(true),
            "--no-futility" => out.no_futility = Some(true),
            "--no-null-move" => out.no_null_move = Some(true),
            "--no-static-eval-prune" => out.no_static_eval_prune = Some(true),
            "--no-tt" => out.no_tt = Some(true),
            "--no-killers" => out.no_killers = Some(true),
            "--no-history" => out.no_history = Some(true),
            "--no-counter" => out.no_counter = Some(true),
            "--no-iid" => out.no_iid = Some(true),
            "--no-lmr" => out.no_lmr = Some(true),
            "--no-lmp" => out.no_lmp = Some(true),
            "--no-beam" => out.no_beam = Some(true),
            "--no-hash-ext" => out.no_hash_ext = Some(true),
            "--no-quiescence" => out.no_quiescence = Some(true),
            "--position" | "-p" => {
                let v = take_value(&mut i, &tok)?;
                if v == "startpos" {
                    out.position = Some(v);
                } else {
                    // A shell-quoted TSFEN arrives as one token. Also accept
                    // an unquoted one: keep appending tokens until we hold a
                    // complete position (ranks + side + move number).
                    let mut pos = v;
                    while i + 1 < args.len()
                        && !args[i + 1].starts_with('-')
                        && !(pos.split_whitespace().count() >= 3 && Board::from_tsfen(&pos).is_ok())
                    {
                        i += 1;
                        pos.push(' ');
                        pos.push_str(&args[i]);
                    }
                    out.position = Some(pos);
                }
            }
            "--go" => out.flags.set(CliFlags::GO),
            "--perft" => {
                let v = take_value(&mut i, &tok)?;
                out.perft = Some(v.parse().map_err(|_| format!("bad perft depth `{v}`"))?);
            }
            "--help" | "-h" => out.flags.set(CliFlags::HELP),
            "--version" | "-V" => out.flags.set(CliFlags::VERSION),
            "--" => {
                out.commands.extend_from_slice(&args[i + 1..]);
                break;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag `{other}` — see `--help`"));
            }
            other => out.commands.push(other.to_string()),
        }
        i += 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── square parsing ─────────────────────────────────────────
    #[test]
    fn parse_square_algebraic() {
        assert_eq!(parse_square("a1"), Some((0, 0)));
        assert_eq!(parse_square("f19"), Some((18, 5)));
        assert_eq!(parse_square("z36"), Some((35, 25)));
        assert_eq!(parse_square("A36"), Some((35, 26))); // files 27-36 = A-J
        assert_eq!(parse_square("J36"), Some((35, 35)));
        assert_eq!(parse_square("a37"), None); // off board
        assert_eq!(parse_square("1a"), None);
        assert_eq!(parse_square(""), None);
    }

    #[test]
    fn parse_square_numeric() {
        assert_eq!(parse_square("1,1"), Some((0, 0)));
        assert_eq!(parse_square("19,6"), Some((18, 5)));
        assert_eq!(parse_square("36,36"), Some((35, 35)));
        assert_eq!(parse_square("0,1"), None); // 1-based only
        assert_eq!(parse_square("37,1"), None);
        assert_eq!(parse_square("19,"), None);
    }

    #[test]
    fn file_char_roundtrip() {
        for col in 0..36 {
            let c = file_char(col);
            assert_eq!(parse_file(c), Some(col), "col {col}");
        }
        // files are a-z then A-J; anything else is invalid
        assert_eq!(parse_file('k'), Some(10));
        assert_eq!(parse_file('z'), Some(25));
        assert_eq!(parse_file('J'), Some(35));
        assert_eq!(parse_file('1'), None);
        assert_eq!(parse_file('K'), None); // no second uppercase range
        assert_eq!(parse_file('&'), None);
    }

    // ── move naming ────────────────────────────────────────────
    /// Name of the first legal move in the current position (always valid).
    fn first_move_name() -> String {
        let board = Board::initial();
        move_name(
            &board
                .legal_moves()
                .into_iter()
                .next()
                .expect("initial position must have legal moves"),
        )
    }

    #[test]
    fn move_name_roundtrip() {
        let board = Board::initial();
        let m = board
            .legal_moves()
            .into_iter()
            .next()
            .expect("startpos has moves");
        let name = move_name(&m);
        // name = file + rank (1-36) + file + rank, optional '+'
        let body = name.trim_end_matches('+');
        let mut chars = body.chars();
        let f1 = parse_file(chars.next().expect("char must exist"));
        let mut digits = String::new();
        let mut f2 = ' ';
        for c in chars.by_ref() {
            if c.is_ascii_alphabetic() {
                f2 = c;
                break;
            }
            digits.push(c);
        }
        let digits2: String = chars.collect();
        let f2p = parse_file(f2);
        assert!(f1.is_some() && f2p.is_some());
        assert!(!digits.is_empty() && !digits2.is_empty());
        assert!(
            digits.parse::<usize>().expect("digits must parse to usize") >= 1
                && digits.parse::<usize>().expect("digits must parse to usize") <= 36
        );
        // roundtrip: the name must parse back to the same move
        let parsed = parse_move(&board, &name).expect("move_name must be parseable");
        assert_eq!(parsed.raw().from_sq, m.raw().from_sq);
        assert_eq!(parsed.raw().to_sq, m.raw().to_sq);
    }

    #[test]
    fn parse_move_variants() {
        let board = Board::initial();
        let base = first_move_name();
        let base = base.trim_end_matches('+').to_string();
        // split into two squares (file letter + 1-2 digit rank, twice)
        let (sq1, sq2) = {
            let mut chars = base.chars();
            let f1 = chars.next().expect("char must exist");
            let mut d1 = String::new();
            let mut f2 = ' ';
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    f2 = c;
                    break;
                }
                d1.push(c);
            }
            (
                format!("{f1}{d1}"),
                format!("{}{}", f2, chars.by_ref().collect::<String>()),
            )
        };
        let m1 = parse_move(&board, &format!("{sq1}{sq2}")).expect("algebraic");
        let m2 = parse_move(&board, &format!("{sq1}-{sq2}")).expect("dashed");
        assert_eq!(m1.raw().from_sq, m2.raw().from_sq);
        assert_eq!(m1.raw().to_sq, m2.raw().to_sq);
        // numeric form row,col-row,col
        let (r1, c1) = (
            m1.raw().from_sq as usize / 36 + 1,
            m1.raw().from_sq as usize % 36 + 1,
        );
        let (r2, c2) = (
            m1.raw().to_sq as usize / 36 + 1,
            m1.raw().to_sq as usize % 36 + 1,
        );
        let m3 = parse_move(&board, &format!("{r1},{c1}-{r2},{c2}")).expect("numeric");
        assert_eq!(m1.raw().from_sq, m3.raw().from_sq);
        assert_eq!(m1.raw().to_sq, m3.raw().to_sq);
        // illegal / malformed
        assert!(parse_move(&board, "a1a2").is_err());
        assert!(parse_move(&board, "zzzz").is_err());
        assert!(parse_move(&board, "").is_err());
    }

    #[test]
    fn parse_move_error_is_helpful() {
        let board = Board::initial();
        let err = parse_move(&board, "a1a2").unwrap_err();
        assert!(
            err.contains("no legal moves from a1") || err.contains("not legal"),
            "got: {err}"
        );
        let err2 = parse_move(&board, "q99q99").unwrap_err();
        assert!(err2.contains("bad square"), "got: {err2}");
    }

    // ── command execution ──────────────────────────────────────
    fn run_cmds(lines: &[&str]) -> (Board, Options, Vec<String>) {
        let mut board = Board::initial();
        let mut opt = Options::default();
        let mut hist = Vec::new();
        for l in lines {
            if !execute(l, &mut board, &mut opt, &mut hist) {
                break;
            }
        }
        (board, opt, hist)
    }

    #[test]
    fn execute_quit_stops_repl() {
        assert!(!execute(
            "quit",
            &mut Board::initial(),
            &mut Options::default(),
            &mut Vec::new()
        ));
        assert!(!execute(
            "exit",
            &mut Board::initial(),
            &mut Options::default(),
            &mut Vec::new()
        ));
        assert!(execute(
            "help",
            &mut Board::initial(),
            &mut Options::default(),
            &mut Vec::new()
        ));
    }

    #[test]
    fn debug_move_analyzes_without_changing_the_session_position() {
        let mut board = Board::initial();
        let move_token = move_name(&board.legal_moves()[0]);
        let original = board.to_tsfen();
        let mut opt = Options::default();
        let mut hist = Vec::new();

        assert!(execute(
            &format!("debug move {move_token} 2"),
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(board.to_tsfen(), original);
    }

    #[test]
    fn execute_move_undo_and_history() {
        // derive two actually-legal moves from the position sequence
        let mut probe = Board::initial();
        let m1 = move_name(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        probe.apply(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        let m2 = move_name(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        drop(probe);

        let (board, _, hist) = run_cmds(&[&format!("move {m1}"), &format!("move {m2}"), "undo"]);
        assert_eq!(
            hist.len(),
            1,
            "one move remains after undo, hist = {hist:?}"
        );
        assert_eq!(hist[0], m1);
        // black + white played, white's move undone → white to move again
        assert_eq!(board.side_to_move(), Color::White);
    }

    #[test]
    fn execute_new_clears_history() {
        let m1 = first_move_name();
        let (board, _, hist) = run_cmds(&[&format!("move {m1}"), "new"]);
        assert_eq!(hist, [] as [std::string::String; 0]);
        assert_eq!(board.move_number(), 1);
        assert_eq!(board.piece_count(Color::Black), 402);
    }

    #[test]
    fn execute_unknown_command_is_not_fatal() {
        let (board, _, _) = run_cmds(&["definitely-not-a-command", "fen"]);
        assert_eq!(board.piece_count(Color::Black), 402);
    }

    #[test]
    fn execute_fen_command() {
        let (board, _, _) = run_cmds(&["fen"]);
        assert!(board.to_tsfen().ends_with(" b 1"));
    }

    #[test]
    fn execute_save_load_roundtrip() {
        let path = "/tmp/taikyoku_cli_test_save.json";
        let _ = std::fs::remove_file(path);
        let mut probe = Board::initial();
        let m1 = move_name(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        probe.apply(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        let m2 = move_name(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        drop(probe);

        let (mut board, mut opt, mut hist) =
            run_cmds(&[&format!("move {m1}"), &format!("move {m2}")]);
        assert!(execute(
            &format!("save {path}"),
            &mut board,
            &mut opt,
            &mut hist
        ));
        // reset and load
        assert!(execute("new", &mut board, &mut opt, &mut hist));
        assert_eq!(hist, [] as [std::string::String; 0]);
        assert!(execute(
            &format!("load {path}"),
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0], m1);
        // board matches the saved TSFEN
        let gf: GameFile =
            serde_json::from_str(&std::fs::read_to_string(path).expect("file must exist"))
                .expect("valid json");
        assert_eq!(board.to_tsfen(), gf.tsfen);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn execute_position_command() {
        let tsfen = Board::initial().to_tsfen();
        let (board, _, _) = run_cmds(&[&format!("position {tsfen}")]);
        assert_eq!(board.piece_count(Color::Black), 402);
    }

    #[test]
    fn execute_bad_position_keeps_board() {
        let (board, _, _) = run_cmds(&["position garbage-tsfen"]);
        // board unchanged (still the initial position)
        assert_eq!(board.piece_count(Color::Black), 402);
        assert_eq!(board.move_number(), 1);
    }

    // ── command-line flags ─────────────────────────────────────
    fn argv(tokens: &[&str]) -> Vec<String> {
        tokens
            .iter()
            .map(std::string::ToString::to_string)
            .collect()
    }

    #[test]
    fn parse_args_reads_engine_flags() {
        let a = parse_args(&argv(&[
            "--depth",
            "6",
            "--movetime",
            "1500",
            "--threads",
            "4",
            "--hash",
            "128",
            "--position",
            "startpos",
            "--go",
        ]))
        .expect("flags must parse");
        assert_eq!(a.depth, Some(6));
        assert_eq!(a.movetime, Some(1500));
        assert_eq!(a.threads, Some(4));
        assert_eq!(a.hash_mb, Some(128));
        assert_eq!(a.position.as_deref(), Some("startpos"));
        assert!(a.flags.has(CliFlags::GO));
        assert!(!a.flags.has(CliFlags::HELP));
        assert_eq!(a.commands, [] as [std::string::String; 0]);
    }

    #[test]
    fn parse_args_keeps_traditional_commands() {
        // Flags first, then the pre-flags argv behaviour: bare tokens are
        // commands, joined with spaces and `&&`-chained.
        let a = parse_args(&argv(&["--threads", "2", "status"])).expect("must parse");
        assert_eq!(a.threads, Some(2));
        assert_eq!(a.commands, vec!["status"]);
        assert_eq!(a.commands.join(" "), "status");
        // short aliases + `--` terminator + bare perft command
        let a =
            parse_args(&argv(&["-d", "4", "-t", "500", "--", "perft", "2"])).expect("must parse");
        assert_eq!(a.depth, Some(4));
        assert_eq!(a.movetime, Some(500));
        assert_eq!(a.commands, vec!["perft", "2"]);
        // short help
        assert!(
            parse_args(&argv(&["-h"]))
                .expect("-h parses")
                .flags
                .has(CliFlags::HELP)
        );
    }

    #[test]
    fn parse_args_rejects_bad_values() {
        assert!(parse_args(&argv(&["--depth"])).is_err(), "missing value");
        assert!(parse_args(&argv(&["--depth", "x"])).is_err(), "bad number");
        assert!(
            parse_args(&argv(&["--threads", "0"])).is_err(),
            "zero workers"
        );
        assert!(
            parse_args(&argv(&["--threads", "lots"])).is_err(),
            "non-number"
        );
        assert!(parse_args(&argv(&["--hash", "0"])).is_err(), "zero hash");
        assert!(parse_args(&argv(&["--nope"])).is_err(), "unknown flag");
    }

    #[test]
    fn parse_args_position_accepts_quoted_and_split_tsfen() {
        // quoted: one token, parses immediately
        let tsfen = Board::initial().to_tsfen();
        let a = parse_args(&argv(&["--position", &tsfen, "status"])).expect("quoted parses");
        assert_eq!(a.position.as_deref(), Some(tsfen.as_str()));
        assert_eq!(
            a.commands,
            vec!["status"],
            "commands after a full TSFEN stay commands"
        );
        // unquoted: three tokens (ranks side number) reassembled
        let parts: Vec<&str> = tsfen.split_whitespace().collect();
        assert_eq!(parts.len(), 3, "TSFEN must be ranks + side + move number");
        let a =
            parse_args(&argv(&["--position", parts[0], parts[1], parts[2]])).expect("split parses");
        assert_eq!(a.position.as_deref(), Some(tsfen.as_str()));
    }

    #[test]
    fn parse_args_reads_version_and_presets() {
        let a = parse_args(&argv(&["--version"])).expect("version flag parses");
        assert!(a.flags.has(CliFlags::VERSION));
        let a = parse_args(&argv(&["--config", "minimal"])).expect("preset parses");
        assert_eq!(a.config.as_deref(), Some("minimal"));
        let a = parse_args(&argv(&["--classic"])).expect("shortcut parses");
        assert_eq!(a.config.as_deref(), Some("classic"));
        assert!(parse_args(&argv(&["--config", "turbo"])).is_err());
    }

    #[test]
    fn setoption_threads_stores_and_caps() {
        let mut board = Board::initial();
        let mut opt = Options::default();
        let mut hist = Vec::new();
        assert_eq!(opt.threads, taikyokushogi::search::DEFAULT_THREADS);
        assert!(execute(
            "setoption threads 4",
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(opt.threads, 4);
        // above the cap → clamped to MAX_THREADS
        let over = taikyokushogi::search::MAX_THREADS * 2;
        assert!(execute(
            &format!("setoption threads {over}"),
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(opt.threads, taikyokushogi::search::MAX_THREADS);
        // 0 rejected, previous value kept
        assert!(execute(
            "setoption threads 0",
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(opt.threads, taikyokushogi::search::MAX_THREADS);
        // garbage rejected, previous value kept
        assert!(execute(
            "setoption threads banana",
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(opt.threads, taikyokushogi::search::MAX_THREADS);
    }

    #[test]
    fn setoption_hash_resizes_the_session_searcher() {
        let mut board = Board::initial();
        let mut opt = Options::default();
        let mut hist = Vec::new();
        assert!(execute("setoption hash 8", &mut board, &mut opt, &mut hist));
        let actual = opt.searcher.hash_mb();
        assert!(actual >= 1, "the table must report a real size");
        // the reported size is the allocated one (round trip)
        assert!(execute(
            "setoption hash 16",
            &mut board,
            &mut opt,
            &mut hist
        ));
        let actual = opt.searcher.hash_mb();
        assert!(actual >= 1);
        // garbage rejected
        assert!(execute(
            "setoption hash huge",
            &mut board,
            &mut opt,
            &mut hist
        ));
        assert_eq!(opt.searcher.hash_mb(), actual, "bad value keeps the table");
    }

    #[test]
    fn execute_undo_multiple_and_preset() {
        let m1 = first_move_name();
        let mut probe = Board::initial();
        probe.apply(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        let m2 = move_name(
            &probe
                .legal_moves()
                .into_iter()
                .next()
                .expect("probe must have legal moves"),
        );
        let (board, opt, hist) = run_cmds(&[
            &format!("move {m1}"),
            &format!("move {m2}"),
            "undo 2",
            "preset minimal",
        ]);
        assert!(hist.is_empty(), "two moves undone, hist = {hist:?}");
        assert_eq!(board.move_number(), 1);
        assert_eq!(opt.cfg, SearchConfig::minimal());
    }

    #[test]
    fn perft_divide_totals_match_perft() {
        let mut board = Board::initial();
        let legal = board.legal_moves().len() as u64;
        // Depth 1: every root move contributes exactly one node.
        let mut total = 0u64;
        for m in board.legal_moves() {
            board.apply(&m);
            total += 1;
            board.undo();
        }
        assert_eq!(total, legal);
        assert_eq!(board.perft(1), legal);
    }

    #[test]
    fn execute_position_accepts_move_suffix() {
        let m1 = first_move_name();
        let (board, _, hist) = run_cmds(&[&format!("position startpos moves {m1}")]);
        assert_eq!(hist, vec![m1]);
        assert_eq!(board.move_number(), 1);
        assert_eq!(board.side_to_move(), Color::White);
    }

    #[test]
    fn execute_go_multipv_exposes_root_candidates() {
        let mut board = Board::initial();
        let mut opt = Options::default();
        let mut hist = Vec::new();
        assert!(execute(
            "go depth 1 multipv 3",
            &mut board,
            &mut opt,
            &mut hist
        ));
        let roots = taikyokushogi::searcher_root_candidates(&opt.searcher, 3);
        assert!(
            !roots.is_empty(),
            "a depth-1 search must fill root candidates"
        );
    }

    #[test]
    fn execute_go_searchmoves_keeps_uppercase_file_letters() {
        // Columns 27..=36 are written `A`..=`J`; keyword matching lowercases
        // the `go` arguments, so a bare move must be parsed from the original
        // token or the uppercase spelling silently stops being legal.
        let upper = Board::initial()
            .legal_moves()
            .into_iter()
            .map(|m| move_name(&m))
            .find(|n| n.chars().any(|c| c.is_ascii_uppercase()))
            .expect("the initial position has moves in columns A-J");
        let mut board = Board::initial();
        let mut opt = Options::default();
        let mut hist = Vec::new();
        assert!(execute(
            &format!("go depth 1 searchmoves {upper}"),
            &mut board,
            &mut opt,
            &mut hist
        ));
        let roots = taikyokushogi::searcher_root_candidates(&opt.searcher, 8);
        assert_ne!(roots.len(), 0, "root candidates should not be empty");
        assert!(
            roots.iter().all(|(m, _)| move_name(m) == upper),
            "root candidates must all be `{upper}`, got {:?}",
            roots.iter().map(|(m, _)| move_name(m)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn keyword_start_stops_at_first_non_numeric_token() {
        assert_eq!(keyword_start(&[]), 0);
        assert_eq!(keyword_start(&["2", "3", "200", "threadsA", "4"]), 3);
        assert_eq!(keyword_start(&["0", "10", "100", "2", "3", "500"]), 6);
        assert_eq!(keyword_start(&["-10", "+5", "50"]), 3);
        assert_eq!(keyword_start(&["threadsA", "4"]), 0);
    }

    #[test]
    fn parse_match_keywords_handles_threads_and_fallbacks() {
        let kw = parse_match_keywords(&[
            "movetime", "250", "maxplies", "30", "threadsA", "4", "threadsB", "2",
        ]);
        assert_eq!(kw.movetime, Some(250));
        assert_eq!(kw.max_plies, Some(30));
        assert_eq!(kw.threads_a, 4);
        assert_eq!(kw.threads_b, 2);

        // nothing given: options stay None (each command keeps its default),
        // workers default to plain single-threaded search
        let kw = parse_match_keywords(&[]);
        assert_eq!(kw.movetime, None);
        assert_eq!(kw.max_plies, None);
        assert_eq!((kw.threads_a, kw.threads_b), (1, 1));

        // per-side time budgets and networks; `net` sets both sides
        let kw = parse_match_keywords(&[
            "movetimeA",
            "100",
            "movetimeB",
            "200",
            "netA",
            "a.tkn",
            "netB",
            "b.tkn.zst",
        ]);
        assert_eq!(kw.movetime_a, Some(100));
        assert_eq!(kw.movetime_b, Some(200));
        assert_eq!(kw.net_a.as_deref(), Some("a.tkn"));
        assert_eq!(kw.net_b.as_deref(), Some("b.tkn.zst"));
        let kw = parse_match_keywords(&["net", "shared.tkn"]);
        assert_eq!(kw.net_a.as_deref(), Some("shared.tkn"));
        assert_eq!(kw.net_b.as_deref(), Some("shared.tkn"));

        // case-insensitive keys; bad values never override the previous one
        let kw = parse_match_keywords(&[
            "THREADSA", "3", "threadsA", "0", "threadsB", "x", "junk", "movetime", "soon",
        ]);
        assert_eq!(kw.threads_a, 3, "0 must not override the valid 3");
        assert_eq!(kw.threads_b, 1, "unparsable must not override");
        assert_eq!(kw.movetime, None, "unparsable movetime falls back");
    }
}
