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

//! Parallel self-play for Taikyoku Shogi.
use crate::board::Board;
use crate::search::search;
use crate::types::{BLACK, EMPTY_CELL, GameResult, cell_color, cell_piece};

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::thread::JoinHandle;

/// Samples and the game record produced by one self-play game.
type GameOutcome = (Vec<TrainingSample>, GameRecord);
/// Handle of a worker/writer/db thread that reports a `Result`.
type WorkerHandle = JoinHandle<Result<(), String>>;
/// A chosen move and its search telemetry (move, score, nodes, time).
type MovePick = (crate::types::Move, i32, u64, u64);

use crossbeam::channel::{Receiver, Sender, bounded};

#[derive(Debug, Clone)]
pub struct SelfPlayConfig {
    pub num_games: usize,
    pub num_workers: usize,
    pub depth: u32,
    pub time_limit_ms: u64,
    pub max_moves: u32,
    pub output_dir: String,
    pub save_interval: usize,
    pub sqlite_path: Option<String>,
    /// Random legal moves played at the start of every game (seeded by
    /// `seed` and the game id) so that the otherwise deterministic engine
    /// produces different games. Opening positions are not recorded.
    pub opening_plies: u32,
    /// Seed of the opening randomisation.
    pub seed: u64,
    /// NNUE network used by the searches (`None` = hand-crafted evaluator).
    pub net: Option<Arc<crate::eval::nnue::Network>>,
    /// Hard node budget per searched move (`0` = unlimited). Node-limited
    /// self-play is reproducible across machines; the wall-clock limit is not.
    pub node_limit: u64,
    /// Declare a win when one side has led the material score by at least
    /// [`SelfPlayConfig::adjudicate_margin`] for
    /// [`SelfPlayConfig::adjudicate_plies`] consecutive plies. Off by default
    /// (games run to a royal capture, drawn at `max_moves`).
    pub adjudicate: bool,
    /// Material lead that triggers adjudication, in internal units
    /// (pawn = 500). Ignored when `adjudicate` is false.
    ///
    /// The default is deliberately large (`200_000` = 400 pawns): a single
    /// Taikyoku capture can be worth more than a chess-sized 30-pawn margin,
    /// and a small margin would end games before they produce any endgame
    /// positions.
    pub adjudicate_margin: i32,
    /// Consecutive plies a side must hold the material lead before the game
    /// is adjudicated.
    pub adjudicate_plies: u32,
    /// Declare a draw when the material score stays within this band
    /// (absolute, internal units) for `adjudicate_draw_plies` consecutive
    /// plies. `0` disables draw adjudication.
    pub adjudicate_draw_margin: i32,
    /// Consecutive plies the material score must stay inside
    /// [`SelfPlayConfig::adjudicate_draw_margin`] to award a draw.
    pub adjudicate_draw_plies: u32,
    /// Declare a win when the search score (from Black's point of view)
    /// exceeds this margin for `adjudicate_score_plies` consecutive plies.
    /// `0` disables score adjudication; it is noisier than material.
    pub adjudicate_score_margin: i32,
    /// Consecutive plies the score adjudication margin must hold.
    pub adjudicate_score_plies: u32,
    /// Sample among the top-`top_k` root moves for the first
    /// `diversity_plies` searched plies (not opening plies). `top_k <= 1`
    /// disables it and always plays the best move.
    pub top_k: usize,
    /// Softmax temperature for [`SelfPlayConfig::top_k`] sampling (higher =
    /// flatter). `0` means greedy (first candidate).
    pub temperature: f64,
    /// Number of searched plies (after the random opening) that use
    /// top-k sampling. `0` disables diversity sampling.
    pub diversity_plies: u32,
    /// Drop duplicate positions by Zobrist hash before writing them.
    pub dedup: bool,
    /// Skip writing training samples whose best move is tactical (capture,
    /// igui, range capture or promotion) or whose score is mate-like
    /// (`|score| >= max_abs_score`). Off by default: the move is stored in
    /// TKD1 v2, so `train.py` applies the same filter later without losing
    /// the raw dataset.
    pub filter_tactical: bool,
    /// Absolute score at or above which a label is considered mate-like.
    pub max_abs_score: i32,
}

impl Default for SelfPlayConfig {
    fn default() -> Self {
        Self {
            num_games: 4,
            num_workers: 2,
            depth: 2,
            time_limit_ms: 500,
            max_moves: 500,
            output_dir: "training_data".to_string(),
            save_interval: 100,
            sqlite_path: Some("training_data/games.db".to_string()),
            opening_plies: 8,
            seed: 1,
            net: None,
            node_limit: 0,
            adjudicate: false,
            adjudicate_margin: 200_000,
            adjudicate_plies: 8,
            adjudicate_draw_margin: 0,
            adjudicate_draw_plies: 0,
            adjudicate_score_margin: 0,
            adjudicate_score_plies: 0,
            top_k: 1,
            temperature: 1.0,
            diversity_plies: 0,
            dedup: true,
            // Keep every position by default: TKD1 v2 stores the move, so the
            // trainer can drop tactical labels later without losing the data.
            filter_tactical: false,
            max_abs_score: 100_000,
        }
    }
}

fn should_stop_game(move_count: u32, max_moves: u32, terminal: Option<GameResult>) -> bool {
    if terminal.is_some() {
        return true;
    }
    max_moves > 0 && move_count >= max_moves
}

/// One training position: the board, the side to move, the search score and
/// the final outcome of the game.
#[derive(Clone, Debug)]
pub struct TrainingSample {
    /// Identifier of the game this sample came from. Unique across selfplay
    /// runs writing into the same directory (the coordinator reserves id
    /// ranges from `selfplay_next_game_id.txt` and/or the SQLite max id), so
    /// the trainer can split train/validation by game safely.
    pub game_id: u32,
    /// `(piece_type & 0x1FF) | (color << 9)` per square; 0 = empty.
    pub board: [u16; 1296],
    pub side_to_move: u8,
    /// Game outcome from the side to move's point of view: -1, 0 or +1.
    pub result: i8,
    /// Score of the search that chose the move, side to move's point of view,
    /// in the engine's internal units (pawn = 500).
    pub score: i32,
    /// Hand-crafted evaluation of the same position (side to move, internal
    /// units). Used by `training/check_label_units.py` to catch label-scale
    /// mistakes before training.
    pub classic_eval: i32,
    /// Ply number within the game (0 = initial position).
    pub ply: u16,
    /// Zobrist hash of the position, used to drop duplicate samples.
    pub hash: u64,
    /// Search best move (TKD1 v2): from/to square, promotion and capture
    /// flags. Readers of v1 files see `has_move = false` instead.
    pub best_from: u16,
    pub best_to: u16,
    pub best_promo: u8,
    pub best_capture: u8,
}

/// File header of the training-sample format "TKD1": magic, u16 version, u16
/// reserved. Version 2 appends the best move and the position hash to every
/// record; v1 files remain readable by the trainer and the GPU reader.
pub const SAMPLE_FILE_HEADER: [u8; 8] = *b"TKD1\x02\x00\x00\x00";

/// Per-directory state file that reserves the next free game id. Without it,
/// every selfplay run would restart ids at 0: the sample writer avoids file
/// collisions, but SQLite (`games.id` PRIMARY KEY) would reject the duplicates
/// and the trainer would group samples from *different runs* as one game.
const GAME_ID_STATE_FILE: &str = "selfplay_next_game_id.txt";

fn next_game_id_state_path(output_dir: &str) -> String {
    format!("{output_dir}/{GAME_ID_STATE_FILE}")
}

/// Next free game id recorded in `output_dir` (0 when absent/corrupt).
fn read_next_game_id(output_dir: &str) -> u64 {
    std::fs::read_to_string(next_game_id_state_path(output_dir))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

/// Reserve `[0, next)` as used. Called *before* the run starts, so even a
/// crashed run never hands out its range again.
fn write_next_game_id(output_dir: &str, next: u64) -> std::io::Result<()> {
    std::fs::create_dir_all(output_dir)?;
    std::fs::write(next_game_id_state_path(output_dir), format!("{next}\n"))
}

/// Highest game id persisted in the SQLite log, plus one (0 when the DB is
/// missing, empty or unreadable). Read-only open: never creates the file.
fn max_db_game_id(db_path: &str) -> u64 {
    use rusqlite::OpenFlags;
    rusqlite::Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|conn| {
            conn.query_row("SELECT COALESCE(MAX(id), -1) FROM games", [], |r| {
                r.get::<_, i64>(0)
            })
        })
        .map_or(0, |v| if v < 0 { 0 } else { v as u64 + 1 })
}

impl TrainingSample {
    /// Append the sparse little-endian TKD1 v2 record to `out`:
    /// `u8 stm | i8 result | i32 score | i32 classic_eval | u16 ply |
    ///  u32 game_id | u16 best_from | u16 best_to | u8 best_promo |
    ///  u8 best_capture | u64 hash | u16 n | n * (u16 sq, u16 piece|color<<9)`.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let n = self.board.iter().filter(|&&c| c != 0).count() as u16;
        out.push(self.side_to_move);
        out.push(self.result as u8);
        out.extend_from_slice(&self.score.to_le_bytes());
        out.extend_from_slice(&self.classic_eval.to_le_bytes());
        out.extend_from_slice(&self.ply.to_le_bytes());
        out.extend_from_slice(&self.game_id.to_le_bytes());
        out.extend_from_slice(&self.best_from.to_le_bytes());
        out.extend_from_slice(&self.best_to.to_le_bytes());
        out.push(self.best_promo);
        out.push(self.best_capture);
        out.extend_from_slice(&self.hash.to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        for (sq, &c) in self.board.iter().enumerate() {
            if c != 0 {
                out.extend_from_slice(&(sq as u16).to_le_bytes());
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
}

/// Tiny deterministic generator for the opening randomisation.
struct SplitMix(u64);
impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Pick an index with probability proportional to `exp(score / temperature)`.
///
/// `temperature <= 0` (or fewer than two candidates) is greedy. The
/// subtraction of the maximum score keeps the exponentials in range for
/// mate-sized labels (`|score|` up to ~1e6).
fn sample_softmax(scores: &[i32], temperature: f64, rng: &mut SplitMix) -> usize {
    if scores.len() <= 1 || temperature <= 0.0 {
        return 0;
    }
    let max = f64::from(*scores.iter().max().unwrap_or(&0));
    let mut total = 0.0;
    let mut weights = Vec::with_capacity(scores.len());
    for &score in scores {
        let w = ((f64::from(score) - max) / temperature).exp();
        total += w;
        weights.push(w);
    }
    if total <= 0.0 || !total.is_finite() {
        return 0;
    }
    let mut draw = (rng.next() as f64 / u64::MAX as f64) * total;
    for (i, w) in weights.iter().enumerate() {
        draw -= w;
        if draw <= 0.0 {
            return i;
        }
    }
    weights.len() - 1
}

#[derive(Clone, Debug)]
pub struct GameMove {
    pub move_number: u16,
    pub from: u16,
    pub to: u16,
    pub promo: u8,
    pub captured_piece: u16,
    pub side: u8,
    pub black_pieces: usize,
    pub white_pieces: usize,
}

#[derive(Clone, Debug)]
pub struct GameRecord {
    pub game_id: u64,
    pub result: i8,
    pub moves: Vec<GameMove>,
    pub total_moves: u32,
    pub depth: u32,
    pub duration_ms: u64,
}

#[derive(Debug, Default)]
pub struct SelfPlayStats {
    pub games_completed: AtomicUsize,
    pub total_moves: AtomicU64,
    pub total_nodes: AtomicU64,
    pub total_time_ms: AtomicU64,
}

impl SelfPlayStats {
    pub fn print(&self) {
        let games = self.games_completed.load(Ordering::Relaxed);
        let moves = self.total_moves.load(Ordering::Relaxed);
        let nodes = self.total_nodes.load(Ordering::Relaxed);
        let time = self.total_time_ms.load(Ordering::Relaxed);
        println!("=== Self-Play Stats ===");
        println!("Games: {games}");
        if games > 0 {
            println!(
                "Moves: {} ({:.1} moves/game)",
                moves,
                moves as f64 / games as f64
            );
        }
        if time > 0 {
            println!(
                "Nodes: {} ({:.0} nps)",
                nodes,
                nodes as f64 / (time as f64 / 1000.0)
            );
        }
        println!("Time: {:.1}s", time as f64 / 1000.0);
    }
}

/// Hand-crafted evaluation of `board` even when a network is attached.
fn classic_eval(board: &mut Board) -> i32 {
    let saved = board.nnue.take();
    let e = crate::eval::evaluate(board);
    board.nnue = saved;
    e
}

struct SelfPlayWorker {
    id: usize,
    config: SelfPlayConfig,
    /// First game id this run may use (reserved by the coordinator so ids
    /// never collide with previous runs in the same output directory).
    game_id_offset: u64,
    stats: Arc<SelfPlayStats>,
    sample_tx: Sender<TrainingSample>,
    game_tx: Sender<GameRecord>,
}

/// Everything a training sample needs besides the board itself.
#[derive(Clone, Copy)]
struct SampleMeta<'a> {
    game_id: u64,
    side: u8,
    score: i32,
    move_count: u32,
    best: &'a crate::types::Move,
}

#[derive(Default)]
struct AdjState {
    mat_run: u32,
    mat_sign: i8,
    draw_run: u32,
    score_run: u32,
    score_sign: i8,
}

struct AdjCtx<'a> {
    board: &'a Board,
    score: i32,
    side: u8,
    in_opening: bool,
}

struct GameFinish {
    game_id: u64,
    result_val: i8,
    move_count: u32,
    depth: u32,
    start: std::time::Instant,
    game_moves: Vec<GameMove>,
}

type FinishedGame = (Vec<TrainingSample>, GameRecord);

fn finalize_game(mut game_samples: Vec<TrainingSample>, fin: GameFinish) -> FinishedGame {
    SelfPlayWorker::label_samples(&mut game_samples, fin.result_val);
    let record = GameRecord {
        game_id: fin.game_id,
        result: fin.result_val,
        moves: fin.game_moves,
        total_moves: fin.move_count,
        depth: fin.depth,
        duration_ms: fin.start.elapsed().as_millis() as u64,
    };
    (game_samples, record)
}

#[derive(Default)]
struct GameSamples {
    samples: Vec<TrainingSample>,
    moves: Vec<GameMove>,
    seen: std::collections::HashSet<u64>,
}

struct RecordPly<'a> {
    board: &'a mut Board,
    game_id: u64,
    move_count: u32,
    best_move: crate::types::Move,
    score: i32,
    side: u8,
    in_opening: bool,
    seen_hashes: &'a mut std::collections::HashSet<u64>,
    game_samples: &'a mut Vec<TrainingSample>,
    game_moves: &'a mut Vec<GameMove>,
}

impl SelfPlayWorker {
    /// Label every sample with the game result from its side's perspective.
    fn label_samples(samples: &mut [TrainingSample], result_val: i8) {
        for s in samples {
            s.result = if s.side_to_move == BLACK {
                result_val
            } else {
                -result_val
            };
        }
    }

    /// Encode the current board as a training sample (piece+color per square).
    fn make_sample(board: &mut Board, meta: SampleMeta<'_>) -> TrainingSample {
        let mut sample = TrainingSample {
            game_id: meta.game_id as u32,
            board: [0; 1296],
            side_to_move: meta.side,
            result: 0,
            score: meta.score,
            classic_eval: classic_eval(board),
            ply: meta.move_count as u16,
            hash: board.hash,
            best_from: meta.best.from_sq,
            best_to: meta.best.to_sq,
            best_promo: u8::from(meta.best.promotion),
            best_capture: u8::from(
                meta.best.captured_piece != 0
                    || meta.best.range_cap
                    || meta.best.mid_piece != 0
                    || meta.best.is_igui,
            ),
        };
        for sq in 0..1296 {
            let cell = board.cells[sq];
            if cell != EMPTY_CELL {
                // Color goes in bit 9: piece types go up to 301 (9 bits).
                sample.board[sq] = (cell_piece(cell) & 0x1FF) | (u16::from(cell_color(cell)) << 9);
            }
        }
        sample
    }

    /// Pick one move: a random opening ply or a searched move.
    /// `None` means no legal move exists (the side to move loses).
    fn pick_move(
        board: &mut Board,
        config: &SelfPlayConfig,
        rng: &mut SplitMix,
        move_count: u32,
    ) -> Option<MovePick> {
        if move_count < config.opening_plies {
            let legal = crate::movegen::generate_legal_moves(board);
            let m = legal.get((rng.next() % legal.len() as u64) as usize)?;
            Some((*m, 0, 0, 0))
        } else {
            let r = search(board, config.depth, config.time_limit_ms);
            let best = r.best_move?;
            let searched_ply = move_count.saturating_sub(config.opening_plies);
            if config.top_k <= 1
                || config.diversity_plies == 0
                || searched_ply >= config.diversity_plies
            {
                return Some((best, r.score, r.nodes, r.time_ms));
            }
            // Diversity sampling: the first searched plies may choose any of
            // the top-k root moves, weighted by their score. This keeps the
            // games from collapsing to the same line under a new network
            // while still preferring good moves.
            let candidates = crate::search::root_candidates(config.top_k);
            if candidates.len() <= 1 {
                return Some((best, r.score, r.nodes, r.time_ms));
            }
            let scores: Vec<i32> = candidates.iter().map(|(_, s)| *s).collect();
            let idx = sample_softmax(&scores, config.temperature, rng);
            let (mv, _) = candidates[idx];
            // The label belongs to the *position*, so it is the score of the
            // fully searched root move (`r.score`). A non-best candidate's
            // score is only a fail-low bound and would poison the dataset.
            Some((mv, r.score, r.nodes, r.time_ms))
        }
    }

    fn record_ply(&self, ctx: RecordPly<'_>) {
        let RecordPly {
            board,
            game_id,
            move_count,
            best_move,
            score,
            side,
            in_opening,
            seen_hashes,
            game_samples,
            game_moves,
        } = ctx;
        let (black_pieces, white_pieces) = (board.piece_list_len[0], board.piece_list_len[1]);
        game_moves.push(GameMove {
            move_number: (move_count + 1) as u16,
            from: best_move.from_sq,
            to: best_move.to_sq,
            promo: u8::from(best_move.promotion),
            captured_piece: best_move.captured_piece,
            side,
            black_pieces,
            white_pieces,
        });
        if in_opening {
            return;
        }
        let tactical = best_move.captured_piece != 0
            || best_move.range_cap
            || best_move.mid_piece != 0
            || best_move.is_igui
            || best_move.promotion;
        let near_mate = self.config.max_abs_score > 0 && score.abs() >= self.config.max_abs_score;
        if self.config.filter_tactical && (tactical || near_mate) {
            return;
        }
        let sample = Self::make_sample(
            board,
            SampleMeta {
                game_id,
                side,
                score,
                move_count,
                best: &best_move,
            },
        );
        if !self.config.dedup || seen_hashes.insert(sample.hash) {
            game_samples.push(sample);
        }
    }

    fn adjudicate(&self, st: &mut AdjState, ctx: &AdjCtx<'_>) -> Option<i8> {
        let (board, score, side, in_opening) = (ctx.board, ctx.score, ctx.side, ctx.in_opening);
        let mat = board.material_score;
        let sign = if mat >= self.config.adjudicate_margin {
            1
        } else if mat <= -self.config.adjudicate_margin {
            -1
        } else {
            0
        };
        if sign != 0 && sign == st.mat_sign {
            st.mat_run += 1;
        } else {
            st.mat_sign = sign;
            st.mat_run = u32::from(sign != 0);
        }
        if sign != 0 && st.mat_run >= self.config.adjudicate_plies.max(1) {
            return Some(sign);
        }
        if !in_opening && self.config.adjudicate_score_margin > 0 {
            let black_score = if side == BLACK { score } else { -score };
            let score_side = if black_score >= self.config.adjudicate_score_margin {
                1i8
            } else if black_score <= -self.config.adjudicate_score_margin {
                -1i8
            } else {
                0i8
            };
            if score_side != 0 && score_side == st.score_sign {
                st.score_run += 1;
            } else {
                st.score_sign = score_side;
                st.score_run = u32::from(score_side != 0);
            }
            if score_side != 0 && st.score_run >= self.config.adjudicate_score_plies.max(1) {
                return Some(score_side);
            }
        }
        if self.config.adjudicate_draw_margin > 0 && self.config.adjudicate_draw_plies > 0 {
            if mat.abs() <= self.config.adjudicate_draw_margin {
                st.draw_run += 1;
            } else {
                st.draw_run = 0;
            }
            if st.draw_run >= self.config.adjudicate_draw_plies {
                return Some(0);
            }
        }
        None
    }

    fn play_one_game(&mut self, game_id: u64) -> GameOutcome {
        let mut board = Board::new();
        board.setup_initial();
        board.set_network(self.config.net.clone());
        crate::search::clear_default_searcher();
        crate::search::set_node_limit(self.config.node_limit);
        let mut rng = SplitMix(self.config.seed ^ game_id.wrapping_mul(0xD1B5_4A32_D192_ED03));
        let start = std::time::Instant::now();
        let mut gs = GameSamples::default();
        let (result_val, move_count) = self.play_loop(&mut board, &mut rng, game_id, &mut gs);
        crate::search::set_node_limit(0);
        finalize_game(
            gs.samples,
            GameFinish {
                game_id,
                result_val,
                move_count,
                depth: self.config.depth,
                start,
                game_moves: gs.moves,
            },
        )
    }

    fn play_loop(
        &mut self,
        board: &mut Board,
        rng: &mut SplitMix,
        game_id: u64,
        gs: &mut GameSamples,
    ) -> (i8, u32) {
        let (mut move_count, mut adj) = (0u32, AdjState::default());
        loop {
            let terminal = board.game_result();
            if should_stop_game(move_count, self.config.max_moves, terminal) {
                return (
                    match terminal {
                        Some(GameResult::BlackWins) => 1,
                        Some(GameResult::WhiteWins) => -1,
                        Some(GameResult::Draw) | None => 0,
                    },
                    move_count,
                );
            }
            let in_opening = move_count < self.config.opening_plies;
            let Some((best_move, score, nodes, time_ms)) =
                Self::pick_move(board, &self.config, rng, move_count)
            else {
                return (if board.side_to_move == BLACK { -1 } else { 1 }, move_count);
            };
            let side = board.side_to_move;
            self.record_ply(RecordPly {
                board,
                game_id,
                move_count,
                best_move,
                score,
                side,
                in_opening,
                seen_hashes: &mut gs.seen,
                game_samples: &mut gs.samples,
                game_moves: &mut gs.moves,
            });
            board.apply_move(&best_move);
            move_count += 1;
            self.stats.total_moves.fetch_add(1, Ordering::Relaxed);
            self.stats.total_nodes.fetch_add(nodes, Ordering::Relaxed);
            self.stats
                .total_time_ms
                .fetch_add(time_ms, Ordering::Relaxed);
            if self.config.adjudicate
                && let Some(v) = self.adjudicate(
                    &mut adj,
                    &AdjCtx {
                        board,
                        score,
                        side,
                        in_opening,
                    },
                )
            {
                return (v, move_count);
            }
        }
    }

    fn run(&mut self) -> Result<(), String> {
        let total_games = self.config.num_games;
        let num_workers = self.config.num_workers.max(1);
        let games_per_worker = total_games.div_ceil(num_workers);
        let my_start = self.id * games_per_worker;
        let my_end = std::cmp::min(my_start + games_per_worker, total_games);
        if my_start >= total_games {
            eprintln!("[worker-{}] no games assigned", self.id);
            return Ok(());
        }
        let my_count = my_end - my_start;
        eprintln!(
            "[worker-{}] will play {} games (ids {}..{})",
            self.id,
            my_count,
            self.game_id_offset + my_start as u64,
            self.game_id_offset + my_end as u64
        );

        for (i, game_id) in (my_start..my_end).enumerate() {
            let global_id = self.game_id_offset + game_id as u64;
            let (samples, record) = self.play_one_game(global_id);
            let n = samples.len();
            let result_str = match record.result {
                1 => "BlackWins",
                -1 => "WhiteWins",
                _ => "Draw",
            };
            // A failed send means the receiving thread is gone: keep going
            // and the run would silently lose every following sample.
            for s in samples {
                if self.sample_tx.send(s).is_err() {
                    return Err(format!(
                        "sample writer stopped (channel closed) — samples of game {global_id} and later are LOST"
                    ));
                }
            }
            if self.game_tx.send(record).is_err() {
                return Err(format!(
                    "database writer stopped (channel closed) — record of game {global_id} LOST"
                ));
            }
            self.stats.games_completed.fetch_add(1, Ordering::Relaxed);
            eprintln!(
                "[worker-{}] game {}/{} (id={}) finished: {} moves, result={}",
                self.id,
                i + 1,
                my_count,
                global_id,
                n,
                result_str
            );
        }
        Ok(())
    }
}

pub struct SelfPlayCoordinator {
    config: SelfPlayConfig,
    game_id_offset: u64,
    stats: Arc<SelfPlayStats>,
    workers: Vec<WorkerHandle>,
    writer_handle: Option<WorkerHandle>,
    db_handle: Option<WorkerHandle>,
    sample_tx: Sender<TrainingSample>,
    game_tx: Sender<GameRecord>,
}

impl SelfPlayCoordinator {
    #[must_use]
    /// # Panics
    ///
    /// Panics on invalid internal state or arguments.
    pub fn new(config: SelfPlayConfig) -> Self {
        // ── Reserve a game-id range unique across runs ──────────────
        // Sources of truth: the per-directory state file and (when enabled)
        // the SQLite max id. The range is written back *before* the run
        // starts, so even a crashed run cannot reuse its ids later.
        let mut offset = read_next_game_id(&config.output_dir);
        if let Some(db) = &config.sqlite_path {
            offset = offset.max(max_db_game_id(db));
        }
        let reserved_end = offset + config.num_games as u64;
        assert!(
            u32::try_from(reserved_end).is_ok(),
            "game id space exhausted: the TKD1 sample format stores u32 game ids"
        );
        if let Err(e) = write_next_game_id(&config.output_dir, reserved_end) {
            eprintln!(
                "[selfplay] warning: could not reserve game ids in {}: {e} \
                 (continuing; the SQLite max-id fallback still protects the database)",
                config.output_dir
            );
        }
        println!(
            "[selfplay] game ids: {offset}..{reserved_end} (unique across runs in {})",
            config.output_dir
        );

        let stats = Arc::new(SelfPlayStats::default());
        let (sample_tx, sample_rx) = bounded(10000);
        let (game_tx, game_rx) = bounded(1000);

        let output_dir = config.output_dir.clone();
        let save_interval = config.save_interval;
        let dedup = config.dedup;
        let writer_handle = std::thread::spawn(move || {
            Self::writer_loop(&sample_rx, &output_dir, save_interval, dedup)
        });

        let db_handle = if let Some(db_path) = &config.sqlite_path {
            let db_path = db_path.clone();
            let output_dir = config.output_dir.clone();
            Some(std::thread::spawn(move || {
                Self::db_loop(&game_rx, &db_path, &output_dir)
            }))
        } else {
            None
        };

        Self {
            config,
            game_id_offset: offset,
            stats,
            workers: Vec::new(),
            writer_handle: Some(writer_handle),
            db_handle,
            sample_tx,
            game_tx,
        }
    }

    fn writer_loop(
        rx: &Receiver<TrainingSample>,
        output_dir: &str,
        save_interval: usize,
        dedup: bool,
    ) -> Result<(), String> {
        // Create output dir, propagating errors instead of silencing them.
        std::fs::create_dir_all(output_dir)
            .map_err(|e| format!("cannot create output dir {output_dir}: {e}"))?;

        // Discover the next free file index so we never overwrite samples
        // from a previous selfplay run in the same output_dir.
        let mut file_count = Self::next_free_index(output_dir);
        let mut buffer: Vec<TrainingSample> = Vec::new();
        let mut seen_hashes = std::collections::HashSet::new();
        let mut last_print = std::time::Instant::now();
        let mut total_saved = 0u64;
        while let Ok(sample) = rx.recv() {
            // Dedup across games as well: the same opening position can be
            // produced by several games and would otherwise up-weight it.
            if dedup && sample.hash != 0 && !seen_hashes.insert(sample.hash) {
                continue;
            }
            buffer.push(sample);
            if buffer.len() >= save_interval {
                let filename = format!("{output_dir}/samples_{file_count:06}.bin");
                let mut data = SAMPLE_FILE_HEADER.to_vec();
                for s in &buffer {
                    s.encode_into(&mut data);
                }
                std::fs::write(&filename, &data).map_err(|e| {
                    format!(
                        "cannot write {filename}: {e} ({} samples LOST)",
                        buffer.len()
                    )
                })?;
                total_saved += buffer.len() as u64;
                println!(
                    "[writer] Saved {} samples (total {}) to {}",
                    buffer.len(),
                    total_saved,
                    filename
                );
                buffer.clear();
                file_count += 1;
            }
            if last_print.elapsed().as_secs() >= 2 {
                last_print = std::time::Instant::now();
                println!("[writer] buffer={} samples pending", buffer.len());
            }
        }
        if !buffer.is_empty() {
            let filename = format!("{output_dir}/samples_{file_count:06}.bin");
            let mut data = SAMPLE_FILE_HEADER.to_vec();
            for s in &buffer {
                s.encode_into(&mut data);
            }
            std::fs::write(&filename, &data).map_err(|e| {
                format!(
                    "cannot write {filename}: {e} ({} samples LOST)",
                    buffer.len()
                )
            })?;
            total_saved += buffer.len() as u64;
            println!(
                "[writer] Flushed {} samples (total {}) to {}",
                buffer.len(),
                total_saved,
                filename
            );
        }
        Ok(())
    }

    /// Returns the smallest `n >= 0` such that `output_dir/samples_{n:06}.bin`
    /// does not yet exist. Used to avoid clobbering samples from earlier runs.
    fn next_free_index(output_dir: &str) -> usize {
        let mut n = 0usize;
        while std::path::Path::new(&format!("{output_dir}/samples_{n:06}.bin")).exists() {
            n += 1;
        }
        n
    }

    /// Persist one game record (game row + all moves in one transaction).
    fn insert_record(conn: &rusqlite::Connection, record: &GameRecord) -> Result<(), String> {
        conn.execute(
            "INSERT INTO games (id, result, total_moves, depth, duration_ms) VALUES (?, ?, ?, ?, ?)",
            rusqlite::params![
                record.game_id as i64,
                i64::from(record.result),
                i64::from(record.total_moves),
                i64::from(record.depth),
                record.duration_ms as i64
            ],
        )
        .map_err(|e| format!("insert game {}: {e}", record.game_id))?;
        let t = conn
            .unchecked_transaction()
            .map_err(|e| format!("transaction for game {}: {e}", record.game_id))?;
        for m in &record.moves {
            t.execute(
                "INSERT INTO moves (game_id, move_number, from_sq, to_sq, promo, captured, side, black_pieces, white_pieces) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                rusqlite::params![
                    record.game_id as i64,
                    i64::from(m.move_number),
                    i64::from(m.from),
                    i64::from(m.to),
                    i64::from(m.promo),
                    i64::from(m.captured_piece),
                    i64::from(m.side),
                    m.black_pieces as i64,
                    m.white_pieces as i64,
                ],
            )
            .map_err(|e| format!("insert move {} of game {}: {e}", m.move_number, record.game_id))?;
        }
        t.commit()
            .map_err(|e| format!("commit game {}: {e}", record.game_id))
    }

    fn db_loop(rx: &Receiver<GameRecord>, db_path: &str, output_dir: &str) -> Result<(), String> {
        std::fs::create_dir_all(output_dir)
            .map_err(|e| format!("cannot create dir {output_dir}: {e}"))?;
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("cannot open {db_path}: {e}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS games (
                id INTEGER PRIMARY KEY,
                result INTEGER NOT NULL,
                total_moves INTEGER NOT NULL,
                depth INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                created_at REAL NOT NULL DEFAULT (julianday('now'))
            );
            CREATE TABLE IF NOT EXISTS moves (
                game_id INTEGER NOT NULL,
                move_number INTEGER NOT NULL,
                from_sq INTEGER NOT NULL,
                to_sq INTEGER NOT NULL,
                promo INTEGER NOT NULL,
                captured INTEGER NOT NULL,
                side INTEGER NOT NULL,
                black_pieces INTEGER NOT NULL,
                white_pieces INTEGER NOT NULL,
                PRIMARY KEY (game_id, move_number)
            );",
        )
        .map_err(|e| format!("cannot create schema in {db_path}: {e}"))?;
        let mut total = 0u64;
        let mut failures = 0u64;
        let mut last_err = String::new();
        let mut last_print = std::time::Instant::now();
        while let Ok(record) = rx.recv() {
            total += 1;
            if let Err(e) = Self::insert_record(&conn, &record) {
                failures += 1;
                last_err = e;
            }
            if last_print.elapsed().as_secs() >= 2 {
                last_print = std::time::Instant::now();
                println!("[db] games={total} ({failures} failed) written to {db_path}");
            }
        }
        println!("[db] Done: {total} games written to {db_path} ({failures} failed)");
        if failures > 0 {
            Err(format!(
                "{failures} of {total} games failed to persist in {db_path} \
                 (last error: {last_err}) — the dataset is INCOMPLETE"
            ))
        } else {
            Ok(())
        }
    }

    pub fn start(&mut self) {
        let num_workers = self.config.num_workers.max(1);
        for i in 0..num_workers {
            let tx = self.sample_tx.clone();
            let gx = self.game_tx.clone();
            let config = self.config.clone();
            let stats = self.stats.clone();
            let offset = self.game_id_offset;
            let handle = std::thread::spawn(move || {
                let mut worker = SelfPlayWorker {
                    id: i,
                    config,
                    game_id_offset: offset,
                    stats,
                    sample_tx: tx,
                    game_tx: gx,
                };
                worker.run()
            });
            self.workers.push(handle);
        }
    }

    /// Joins every thread and reports any data loss. Returns `Err` when a
    /// worker, the sample writer or the database writer failed — the caller
    /// must exit non-zero so a broken dataset is never mistaken for success.
    /// # Errors
    ///
    /// Returns an error describing the failure.
    pub fn wait(mut self) -> Result<(), String> {
        let mut errors: Vec<String> = Vec::new();
        for handle in self.workers.drain(..) {
            match handle.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(format!("worker: {e}")),
                Err(p) => errors.push(format!("worker panicked: {p:?}")),
            }
        }
        drop(self.sample_tx);
        drop(self.game_tx);
        if let Some(writer) = self.writer_handle.take() {
            match writer.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(format!("writer: {e}")),
                Err(p) => errors.push(format!("writer panicked: {p:?}")),
            }
        }
        if let Some(db) = self.db_handle.take() {
            match db.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => errors.push(format!("db: {e}")),
                Err(p) => errors.push(format!("db panicked: {p:?}")),
            }
        }
        self.stats.print();
        if errors.is_empty() {
            println!("\nSelf-play completed!");
            Ok(())
        } else {
            eprintln!("\n✗ SELF-PLAY FAILED — possible data loss:");
            for e in &errors {
                eprintln!("  - {e}");
            }
            Err(errors.join("; "))
        }
    }
}

pub fn run_selfplay(config: Option<SelfPlayConfig>) {
    let config = config.unwrap_or_default();
    let max_moves = if config.max_moves == 0 {
        "unlimited".to_string()
    } else {
        config.max_moves.to_string()
    };
    println!(
        "Starting self-play: {} games, {} workers, depth={}, max_moves={}",
        config.num_games, config.num_workers, config.depth, max_moves
    );
    let mut coord = SelfPlayCoordinator::new(config);
    coord.start();
    if coord.wait().is_err() {
        // Data loss was detected (or a writer died): the dataset on disk is
        // incomplete, so the process must not report success.
        std::process::exit(1);
    }
}

#[cfg(all(test, feature = "research-db"))]
mod tests {
    use super::*;

    #[test]
    fn default_config_uses_a_500_move_cap_and_fast_search() {
        let cfg = SelfPlayConfig::default();
        assert_eq!(cfg.max_moves, 500);
        assert!(cfg.depth >= 2);
        assert!(cfg.time_limit_ms > 0);
        // A chess-sized 30-pawn margin is smaller than one big Taikyoku
        // capture and would end most games before any endgame appears.
        assert!(cfg.adjudicate_margin >= 100_000);
    }

    #[test]
    fn diversity_keeps_the_position_search_score_as_the_label() {
        // When diversity sampling picks a non-best root move, that move's
        // score is a fail-low bound, not the position's value. The stored
        // label must stay the fully searched root score.
        let mut board = Board::new();
        board.setup_initial();
        let cfg = SelfPlayConfig {
            depth: 2,
            time_limit_ms: 0,
            node_limit: 2_000,
            opening_plies: 0,
            top_k: 3,
            diversity_plies: 8,
            temperature: 1e9, // flat: sample a candidate almost uniformly
            ..SelfPlayConfig::default()
        };

        let mut found_non_best = false;
        for seed in 1..=64u64 {
            crate::search::clear_default_searcher();
            crate::search::set_node_limit(cfg.node_limit);
            let mut rng = SplitMix(seed);
            let Some((played, label, _, _)) =
                SelfPlayWorker::pick_move(&mut board, &cfg, &mut rng, 0)
            else {
                panic!("legal position");
            };
            crate::search::set_node_limit(0);

            // Repeat the identical search from a clean state: `label` must be
            // that root score, not the sampled candidate's bound.
            crate::search::clear_default_searcher();
            crate::search::set_node_limit(cfg.node_limit);
            let searched = crate::search::search(&mut board, cfg.depth, cfg.time_limit_ms);
            crate::search::set_node_limit(0);

            assert_eq!(
                label, searched.score,
                "a sampled move must not change the position label"
            );
            if Some(played) != searched.best_move {
                found_non_best = true;
                break;
            }
        }
        assert!(
            found_non_best,
            "flat softmax over three candidates should sample a non-best move"
        );
    }

    #[test]
    fn stop_condition_respects_unbounded_mode() {
        assert!(!should_stop_game(1000, 0, None));
        assert!(should_stop_game(1000, 10, None));
        assert!(should_stop_game(10, 10, None));
        assert!(should_stop_game(5, 10, Some(GameResult::Draw)));
    }

    /// Unique scratch dir per test (tests run concurrently in one process).
    fn scratch(name: &str) -> String {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir()
            .join(format!(
                "tk_selfplay_{}_{}_{}",
                name,
                std::process::id(),
                nanos
            ))
            .to_string_lossy()
            .into_owned()
    }

    fn tiny_config(output_dir: &str) -> SelfPlayConfig {
        SelfPlayConfig {
            num_games: 2,
            num_workers: 1,
            depth: 1,
            time_limit_ms: 10,
            max_moves: 6,
            output_dir: output_dir.to_string(),
            save_interval: 1,
            sqlite_path: Some(format!("{output_dir}/games.db")),
            opening_plies: 1,
            seed: 1,
            net: None,
            node_limit: 0,
            adjudicate: false,
            adjudicate_margin: 200_000,
            adjudicate_plies: 8,
            adjudicate_draw_margin: 0,
            adjudicate_draw_plies: 0,
            adjudicate_score_margin: 0,
            adjudicate_score_plies: 0,
            top_k: 1,
            temperature: 1.0,
            diversity_plies: 0,
            dedup: true,
            // These tests exercise ids/writer plumbing on 6-ply games; keep
            // every searched ply so a random capture does not empty the set.
            filter_tactical: false,
            max_abs_score: 100_000,
        }
    }

    #[test]
    fn game_id_state_roundtrip_and_missing() {
        let dir = scratch("state");
        assert_eq!(
            read_next_game_id(&dir),
            0,
            "missing state file means ids start at 0"
        );
        if let Err(e) = write_next_game_id(&dir, 42) {
            panic!("game id file must be writable: {e}");
        }
        assert_eq!(read_next_game_id(&dir), 42);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Audit fix A: two runs into the same directory must not collide — the
    /// second run continues the id range instead of restarting at 0, which
    /// previously made SQLite reject the inserts and made the trainer group
    /// samples of different runs as one game.
    #[test]
    fn second_run_in_same_dir_gets_fresh_game_ids() {
        let dir = scratch("ids");
        for _ in 0..2 {
            let mut coord = SelfPlayCoordinator::new(tiny_config(&dir));
            coord.start();
            if let Err(e) = coord.wait() {
                panic!("both runs must succeed: {e}");
            }
        }
        let conn = rusqlite::Connection::open(format!("{dir}/games.db"))
            .unwrap_or_else(|e| panic!("open db: {e}"));
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM games", [], |r| r.get(0))
            .unwrap_or_else(|e| panic!("query count: {e}"));
        assert_eq!(count, 4, "both runs' games must be persisted");
        let (min, max): (i64, i64) = conn
            .query_row("SELECT MIN(id), MAX(id) FROM games", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap_or_else(|e| panic!("query minmax: {e}"));
        assert_eq!(
            (min, max),
            (0, 3),
            "ids must be 0..3 across runs — no collision, no gap"
        );
        // And the sample writer must not have overwritten run 1's files.
        let samples: usize = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("read_dir: {e}"))
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_name().to_string_lossy().starts_with("samples_"))
            .count();
        assert!(samples >= 2, "each run must write its own sample files");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Audit fix B: a writer that cannot even create its output dir must
    /// surface as a failed run (non-zero exit via `run_selfplay`), not as a
    /// "completed!" message with a lost dataset.
    #[test]
    fn writer_failure_is_reported_not_silenced() {
        let dir = scratch("writerfail");
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir: {e}"));
        let blocker = format!("{dir}/not_a_dir");
        std::fs::write(&blocker, b"x").unwrap_or_else(|e| panic!("write blocker: {e}"));
        let mut cfg = tiny_config(&blocker);
        cfg.sqlite_path = None;
        let mut coord = SelfPlayCoordinator::new(cfg);
        coord.start();
        let Err(err) = coord.wait() else {
            panic!("writer failure must surface")
        };
        assert!(
            err.contains("cannot create output dir"),
            "the write error must reach the coordinator: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
