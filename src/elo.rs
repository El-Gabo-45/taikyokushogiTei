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

//! Elo measurement and statistical testing tools.
//!
//! Provides everything needed to measure engine strength changes:
//!
//! * [`expected_score`] / [`elo_from_score`] — the logistic Elo model.
//! * [`EngineConfig`] — one engine side of a match (depth / movetime / NNUE).
//! * [`play_game`] — play a single engine-vs-engine game.
//! * [`run_match`] — play `N` games (colors alternate) and report W/D/L plus
//!   the Elo difference of A over B with a 95% confidence interval.
//! * [`Sprt`] — sequential probability ratio test (the standard tool for
//!   accepting/rejecting Elo improvements, as used by fishtest).
//! * [`run_sprt`] — run a match under SPRT, stopping as soon as the test
//!   accepts H0 or H1.

use crate::GameResult;
use crate::board::Board;
use crate::search;
use crate::types::Move;

// ============================================================
// Elo math
// ============================================================

/// Logistic model: expected score of A against B for an Elo difference `d`.
///
/// ```rust
/// use taikyokushogi::elo::expected_score;
/// assert!((expected_score(0.0) - 0.5).abs() < 1e-9);
/// assert!((expected_score(400.0) - 10.0f64 / 11.0).abs() < 1e-9);
/// ```
#[must_use]
pub fn expected_score(d: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf(-d / 400.0))
}

/// Inverse of [`expected_score`]: the Elo difference implied by an average
/// score `s` in `[0, 1]`. Clamped so `s = 0` or `s = 1` saturate to ±1200
/// instead of producing infinities.
#[must_use]
pub fn elo_from_score(s: f64) -> f64 {
    let s = s.clamp(1e-6, 1.0 - 1e-6);
    -400.0 * (1.0 / s - 1.0).log10()
}

/// A win/draw/loss tally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wdl {
    pub wins: u64,
    pub draws: u64,
    pub losses: u64,
}

impl Wdl {
    #[must_use]
    pub fn total(&self) -> u64 {
        self.wins + self.draws + self.losses
    }

    /// Average score in points (win = 1, draw = 0.5, loss = 0).
    #[must_use]
    pub fn score(&self) -> f64 {
        let n = self.total();
        if n == 0 {
            return 0.5;
        }
        (self.wins as f64 + 0.5 * self.draws as f64) / n as f64
    }

    /// Variance of the per-game score (trinomial).
    #[must_use]
    pub fn variance(&self) -> f64 {
        let n = self.total();
        if n == 0 {
            return 0.0;
        }
        let s = self.score();
        (self.wins as f64 + 0.25 * self.draws as f64) / n as f64 - s * s
    }

    /// Elo difference of A over B.
    #[must_use]
    pub fn elo(&self) -> f64 {
        elo_from_score(self.score())
    }

    /// 95% half-width confidence interval of [`Wdl::elo`], in Elo points.
    /// Uses the delta method on the logistic transform; degenerate score
    /// distributions (all wins / all losses) fall back to a conservative
    /// estimate so the interval stays finite.
    #[must_use]
    pub fn elo_margin95(&self) -> f64 {
        let n = self.total();
        if n == 0 {
            return 0.0;
        }
        let s = self.score();
        let var = self.variance();
        if var <= 0.0 {
            // Deterministic outcome: pretend the score had a small spread.
            let fake = 0.25 / (n as f64 + 1.0);
            return (1.96 * fake.sqrt() * 400.0 / (std::f64::consts::LN_10 * s * (1.0 - s)))
                .min(2000.0);
        }
        1.96 * (var / n as f64).sqrt() * (400.0 / (std::f64::consts::LN_10 * s * (1.0 - s)))
    }

    #[must_use]
    pub fn elo_interval95(&self) -> (f64, f64) {
        let e = self.elo();
        let m = self.elo_margin95();
        (e - m, e + m)
    }
}

// ============================================================
// Engine configuration & game playing
// ============================================================

/// One engine side of a match.
#[derive(Clone)]
pub struct EngineConfig {
    /// Search depth in plies.
    pub depth: u32,
    /// Hard node budget per move (0 = unlimited). Unlike [`Self::time_ms`],
    /// this is reproducible across machines, so matches can be used as
    /// deterministic regression tests.
    pub nodes: u64,
    /// Wall-clock time budget per move in ms (0 = unlimited).
    pub time_ms: u64,
    /// NNUE network for this side (`None` = hand-crafted evaluator).
    pub net: Option<std::sync::Arc<crate::Network>>,
    /// Lazy SMP workers for this side (1 = plain single-threaded search).
    /// Raise it on one side only to measure what multithreading is worth in
    /// Elo — the A/B test for the SMP search itself.
    pub threads: usize,
}

impl EngineConfig {
    #[must_use]
    pub fn depth(d: u32) -> Self {
        EngineConfig {
            depth: d,
            nodes: 0,
            time_ms: 0,
            net: None,
            threads: search::DEFAULT_THREADS,
        }
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            depth: 2,
            nodes: 0,
            time_ms: 0,
            net: None,
            threads: search::DEFAULT_THREADS,
        }
    }
}

/// Outcome of one played game. `result` is the actual game result (which
/// SIDE won); callers map it to "engine A won / lost" using the colors.
#[derive(Debug, Clone, Copy)]
pub struct GameOutcome {
    pub result: GameResult,
    /// Plies actually played.
    pub plies: u32,
}

/// Search one move for `cfg` using a searcher owned by that side.
///
/// Each side gets its own transposition table: a match must not let one engine
/// reuse (or pollute) the other's cached scores. The node budget belongs to
/// this move, so it is reset afterwards.
fn apply_best(
    board: &mut Board,
    cfg: &EngineConfig,
    searcher: &mut search::Searcher,
) -> Option<Move> {
    board.set_network(cfg.net.clone());
    searcher.set_node_limit(cfg.nodes);
    let r = searcher.search_threads(board, cfg.depth, cfg.time_ms, cfg.threads);
    searcher.set_node_limit(0);
    r.best_move
}

/// Tiny LCG for the randomized openings (same sequence on every platform).
struct OpeningRng(u64);

impl OpeningRng {
    /// Uniform in `0..n`.
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        if n == 0 {
            0
        } else {
            ((self.0 >> 33) as usize) % n
        }
    }
}

/// Which side config plays the side whose `side_to_move` value is `stm`.
/// `WHITE == 1` plays the `white` config, `BLACK == 0` the `black` one —
/// this tiny indirection exists so the colour→config mapping is testable
/// (see `side_configs_follow_the_colour_constants`).
fn cfg_for_side<'a>(stm: u8, white: &'a EngineConfig, black: &'a EngineConfig) -> &'a EngineConfig {
    if stm == crate::types::WHITE {
        white
    } else {
        black
    }
}

/// Play a single engine-vs-engine game from the initial position.
///
/// `white` and `black` describe the engine settings for each side; the
/// `white` config plays the White pieces (`side_to_move == 1`), `black`
/// the Black ones. The game ends when the rules end it, or after
/// `max_plies` plies (`0` = unlimited), in which case it is scored as a
/// draw.
#[must_use]
pub fn play_game(white: &EngineConfig, black: &EngineConfig, max_plies: u32) -> GameOutcome {
    play_game_seeded(white, black, max_plies, 0, 0, 0)
}

/// [`play_game`] with a randomized opening: `opening_plies` uniformly random
/// legal moves are played before the engines take over. The randomizer is
/// seeded with `opening_seed` mixed with `game_index`, so a match is
/// reproducible while its games still diverge (a fixed single-threaded
/// match without openings would otherwise replay the same game over and
/// over — with `opening_plies = 0` the behaviour is exactly that).
#[must_use]
#[allow(clippy::too_many_arguments)]
// Hot movegen / search path: a parameters struct would add indirection without
// improving readability, so the flat signature is kept on purpose.
pub fn play_game_seeded(
    white: &EngineConfig,
    black: &EngineConfig,
    max_plies: u32,
    opening_plies: u32,
    opening_seed: u64,
    game_index: u64,
) -> GameOutcome {
    let mut white_searcher = search::Searcher::new();
    let mut black_searcher = search::Searcher::new();
    play_game_with_searchers(
        white,
        black,
        max_plies,
        opening_plies,
        opening_seed,
        game_index,
        &mut white_searcher,
        &mut black_searcher,
    )
}

/// [`play_game_seeded`] with caller-owned searchers, so a match can reuse the
/// same two tables across games instead of allocating them every time.
#[allow(clippy::too_many_arguments)]
fn play_game_with_searchers(
    white: &EngineConfig,
    black: &EngineConfig,
    max_plies: u32,
    opening_plies: u32,
    opening_seed: u64,
    game_index: u64,
    white_searcher: &mut search::Searcher,
    black_searcher: &mut search::Searcher,
) -> GameOutcome {
    play_game_with_searchers_traced(
        white,
        black,
        max_plies,
        opening_plies,
        opening_seed,
        game_index,
        white_searcher,
        black_searcher,
        |_| {},
    )
}

/// The shared game loop. `on_move` receives every engine move in order; the
/// public entry points use a no-op and the mapping test uses it to check which
/// config actually plays each colour.
#[allow(clippy::too_many_arguments)]
fn play_game_with_searchers_traced<F: FnMut(Move)>(
    white: &EngineConfig,
    black: &EngineConfig,
    max_plies: u32,
    opening_plies: u32,
    opening_seed: u64,
    game_index: u64,
    white_searcher: &mut search::Searcher,
    black_searcher: &mut search::Searcher,
    mut on_move: F,
) -> GameOutcome {
    // A game must not inherit the previous game's transposition table, killers
    // or history: with node-limited searches that state is the only source of
    // run-to-run variation, and clearing it makes a seeded match reproducible.
    white_searcher.clear();
    black_searcher.clear();
    let mut board = Board::new();
    board.setup_initial();
    if opening_plies > 0 {
        let mut rng = OpeningRng(opening_seed ^ game_index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        for _ in 0..opening_plies {
            if board.game_result().is_some() {
                break;
            }
            let moves = crate::movegen::generate_legal_moves(&board);
            if moves.is_empty() {
                break;
            }
            board.apply_move(&moves[rng.below(moves.len())]);
        }
    }
    let mut plies: u32 = 0;
    loop {
        if let Some(r) = board.game_result() {
            return GameOutcome {
                result: to_public(r),
                plies,
            };
        }
        if max_plies > 0 && plies >= max_plies {
            return GameOutcome {
                result: GameResult::Draw,
                plies,
            };
        }
        let stm = board.side_to_move;
        let cfg = cfg_for_side(stm, white, black);
        // Each side searches with its own table and its own settings.
        let searcher = if stm == crate::types::WHITE {
            &mut *white_searcher
        } else {
            &mut *black_searcher
        };
        if let Some(m) = apply_best(&mut board, cfg, searcher) {
            on_move(m);
            board.apply_move(&m);
        } else {
            let r = board.game_result().map_or(GameResult::Draw, to_public);
            return GameOutcome { result: r, plies };
        }
        plies += 1;
    }
}

#[cfg(test)]
type TracedGame = (GameOutcome, Vec<Move>);

/// Test-only variant that records the engine moves (the random opening is not
/// included). Used to verify the seat→config mapping deterministically.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn play_game_seeded_moves(
    white: &EngineConfig,
    black: &EngineConfig,
    max_plies: u32,
    opening_plies: u32,
    opening_seed: u64,
    game_index: u64,
) -> TracedGame {
    let mut white_searcher = search::Searcher::new();
    let mut black_searcher = search::Searcher::new();
    let mut moves = Vec::new();
    let outcome = play_game_with_searchers_traced(
        white,
        black,
        max_plies,
        opening_plies,
        opening_seed,
        game_index,
        &mut white_searcher,
        &mut black_searcher,
        |m| moves.push(m),
    );
    (outcome, moves)
}

/// Convert the internal game result to the public enum.
fn to_public(r: crate::types::GameResult) -> GameResult {
    match r {
        crate::types::GameResult::BlackWins => GameResult::BlackWins,
        crate::types::GameResult::WhiteWins => GameResult::WhiteWins,
        crate::types::GameResult::Draw => GameResult::Draw,
    }
}

/// Map a game result to a win/draw/loss point from A's perspective, given
/// whether A played White in that game.
fn points_from_a(game: GameResult, a_was_white: bool) -> (u64, u64, u64) {
    let a_won = match game {
        GameResult::BlackWins => !a_was_white,
        GameResult::WhiteWins => a_was_white,
        GameResult::Draw => false,
    };
    let draw = game == GameResult::Draw;
    match (a_won, draw) {
        (true, _) => (1, 0, 0),
        (false, true) => (0, 1, 0),
        (false, false) => (0, 0, 1),
    }
}

// ============================================================
// Match
// ============================================================

/// Callback invoked after every finished game:
/// `(game_index, game_result, a_was_white)`.
pub type GameCallback = fn(usize, GameResult, bool);

/// Configuration for a full match.
#[derive(Clone)]
pub struct MatchConfig {
    /// Number of games (colors alternate: A is White on even games).
    pub games: usize,
    pub a: EngineConfig,
    pub b: EngineConfig,
    /// Hard ply cap per game (0 = unlimited).
    pub max_plies: u32,
    /// Uniformly random opening moves before the engines take over
    /// (0 = every game starts from the initial position).
    pub opening_plies: u32,
    /// Base seed for the opening randomizer, mixed with the game index.
    pub opening_seed: u64,
    /// Optional progress callback (e.g. for streaming reports from the CLI).
    pub on_game: Option<GameCallback>,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig {
            games: 10,
            a: EngineConfig::depth(2),
            b: EngineConfig::depth(3),
            max_plies: 500,
            opening_plies: 0,
            opening_seed: 0x9E37_79B9_7F4A_7C15,
            on_game: None,
        }
    }
}

/// Aggregate result of a match, from A's perspective.
#[derive(Debug, Clone)]
pub struct MatchReport {
    pub games: usize,
    pub wdl: Wdl,
    /// Elo of A over B.
    pub elo: f64,
    /// 95% confidence half-width.
    pub margin95: f64,
    /// Plies per game (for diagnostics).
    pub plies: Vec<u32>,
}

impl MatchReport {
    pub fn print(&self) {
        let w = self.wdl;
        println!("=== Match Report ===");
        println!(
            "Games: {}   A: {} - {} - {} B",
            self.games, w.wins, w.draws, w.losses
        );
        println!("Score: {:.3} / {:.1}", w.score(), 0.5 * self.games as f64);
        let (lo, hi) = w.elo_interval95();
        println!(
            "Elo:   {:+.1} ± {:.1} (95%)  [{:+.1}, {:+.1}]",
            self.elo, self.margin95, lo, hi
        );
        if !self.plies.is_empty() {
            let avg: f64 =
                self.plies.iter().map(|&p| f64::from(p)).sum::<f64>() / self.plies.len() as f64;
            println!("Avg plies/game: {avg:.1}");
        }
    }
}

/// Run a full match and return the aggregate report.
#[must_use]
pub fn run_match(cfg: &MatchConfig) -> MatchReport {
    let mut wdl = Wdl::default();
    let mut plies = Vec::with_capacity(cfg.games);
    let mut searcher_a = search::Searcher::new();
    let mut searcher_b = search::Searcher::new();
    for g in 0..cfg.games {
        let a_was_white = g % 2 == 0;
        let (white, black) = if a_was_white {
            (cfg.a.clone(), cfg.b.clone())
        } else {
            (cfg.b.clone(), cfg.a.clone())
        };
        // Keep A's and B's tables associated with their config, not with the
        // colour they happen to play in this game.
        let (white_searcher, black_searcher) = if a_was_white {
            (&mut searcher_a, &mut searcher_b)
        } else {
            (&mut searcher_b, &mut searcher_a)
        };
        let outcome = play_game_with_searchers(
            &white,
            &black,
            cfg.max_plies,
            cfg.opening_plies,
            cfg.opening_seed,
            g as u64,
            white_searcher,
            black_searcher,
        );
        let (w, d, l) = points_from_a(outcome.result, a_was_white);
        wdl.wins += w;
        wdl.draws += d;
        wdl.losses += l;
        plies.push(outcome.plies);
        if let Some(cb) = cfg.on_game {
            cb(g, outcome.result, a_was_white);
        }
    }
    MatchReport {
        games: cfg.games,
        elo: wdl.elo(),
        margin95: wdl.elo_margin95(),
        wdl,
        plies,
    }
}

// ============================================================
// Round-robin / gauntlet tournaments
// ============================================================

/// One engine in a tournament, with a display name.
#[derive(Clone)]
pub struct TournamentEngine {
    pub name: String,
    pub config: EngineConfig,
}

impl TournamentEngine {
    #[must_use]
    pub fn new(name: impl Into<String>, config: EngineConfig) -> Self {
        Self {
            name: name.into(),
            config,
        }
    }
}

/// Configuration for a round-robin or gauntlet tournament.
#[derive(Clone)]
pub struct TournamentConfig {
    /// Engines taking part. In gauntlet mode the first entry is the subject
    /// and every other engine plays only against it.
    pub engines: Vec<TournamentEngine>,
    /// Games per pairing (colors alternate). Total pairings are played
    /// `rounds` times, so `games_per_pair * rounds` games per pair.
    pub games_per_pair: usize,
    pub rounds: usize,
    /// If true, play engine 0 against each other engine (gauntlet) instead of
    /// every pair (round-robin).
    pub gauntlet: bool,
    /// Hard ply cap per game (0 = unlimited).
    pub max_plies: u32,
    /// Uniformly random opening moves before the engines take over.
    pub opening_plies: u32,
    pub opening_seed: u64,
}

impl Default for TournamentConfig {
    fn default() -> Self {
        Self {
            engines: Vec::new(),
            games_per_pair: 2,
            rounds: 1,
            gauntlet: false,
            max_plies: 500,
            opening_plies: 0,
            opening_seed: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

/// One engine's standing in a tournament (from its own perspective).
#[derive(Debug, Clone)]
pub struct Standing {
    pub name: String,
    pub wdl: Wdl,
    pub games: usize,
    /// Points per game in `[0, 1]`.
    pub score: f64,
    /// Elo implied by `score` against the field (informational; the field is
    /// not a single opponent, so this is not a true rating).
    pub elo: f64,
}

/// Aggregate result of a tournament.
#[derive(Debug, Clone)]
pub struct TournamentReport {
    /// Standings sorted best-first (score, then wins).
    pub standings: Vec<Standing>,
    pub games: usize,
}

impl TournamentReport {
    pub fn print(&self) {
        println!("=== Tournament: {} games ===", self.games);
        println!(
            "{:<20} {:>4} {:>4} {:>4} {:>6} {:>8}",
            "engine", "W", "D", "L", "score", "elo"
        );
        for s in &self.standings {
            println!(
                "{:<20} {:>4} {:>4} {:>4} {:>6.3} {:>+8.1}",
                s.name, s.wdl.wins, s.wdl.draws, s.wdl.losses, s.score, s.elo
            );
        }
    }
}

/// One unordered pairing of engine indices.
type EnginePair = (usize, usize);

/// Play every requested pairing and return the standings.
///
/// In round-robin mode every unordered pair `(i, j)` is played; in gauntlet
/// mode engine 0 plays each of the others. Within a pairing colors alternate,
/// and the opening seed is mixed with the global game counter so games differ.
#[must_use]
pub fn run_tournament(cfg: &TournamentConfig) -> TournamentReport {
    let n = cfg.engines.len();
    let mut wdl = vec![Wdl::default(); n];
    let mut games = 0usize;
    if n < 2 {
        return TournamentReport {
            standings: Vec::new(),
            games: 0,
        };
    }

    let pairs: Vec<EnginePair> = if cfg.gauntlet {
        (1..n).map(|k| (0, k)).collect()
    } else {
        (0..n)
            .flat_map(|i| ((i + 1)..n).map(move |j| (i, j)))
            .collect()
    };

    let per_pair = cfg.games_per_pair * cfg.rounds.max(1);
    for (i, j) in pairs {
        for g in 0..per_pair {
            let i_white = g % 2 == 0;
            let (white, black) = if i_white {
                (&cfg.engines[i].config, &cfg.engines[j].config)
            } else {
                (&cfg.engines[j].config, &cfg.engines[i].config)
            };
            let outcome = play_game_seeded(
                white,
                black,
                cfg.max_plies,
                cfg.opening_plies,
                cfg.opening_seed,
                games as u64,
            );
            games += 1;
            // Points for engine `i`; the complementary result is engine `j`'s.
            let (wi, di, li) = points_from_a(outcome.result, i_white);
            wdl[i].wins += wi;
            wdl[i].draws += di;
            wdl[i].losses += li;
            wdl[j].wins += li;
            wdl[j].draws += di;
            wdl[j].losses += wi;
        }
    }

    let mut standings: Vec<Standing> = cfg
        .engines
        .iter()
        .zip(wdl)
        .map(|(engine, wdl)| {
            let score = wdl.score();
            Standing {
                name: engine.name.clone(),
                games: wdl.total() as usize,
                wdl,
                score,
                elo: elo_from_score(score),
            }
        })
        .collect();
    standings.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.wdl.wins.cmp(&a.wdl.wins))
            .then_with(|| a.name.cmp(&b.name))
    });

    TournamentReport { standings, games }
}

// ============================================================
// SPRT
// ============================================================

/// SPRT hypothesis bounds: H0 = "elo ≤ elo0", H1 = "elo ≥ elo1".
#[derive(Debug, Clone, Copy)]
pub struct Sprt {
    pub elo0: f64,
    pub elo1: f64,
    /// Type-I error probability (default 0.05).
    pub alpha: f64,
    /// Type-II error probability (default 0.05).
    pub beta: f64,
}

impl Default for Sprt {
    fn default() -> Self {
        Sprt {
            elo0: 0.0,
            elo1: 10.0,
            alpha: 0.05,
            beta: 0.05,
        }
    }
}

impl Sprt {
    fn bounds(&self) -> (f64, f64) {
        (
            self.beta.ln() - (1.0 - self.alpha).ln(),
            (1.0 - self.beta).ln() - self.alpha.ln(),
        )
    }

    /// Log-likelihood ratio after the given WDL, under the Gaussian
    /// approximation used by fishtest / bayeselo.
    #[must_use]
    pub fn llr(&self, wdl: &Wdl) -> f64 {
        let n = wdl.total();
        if n == 0 {
            return 0.0;
        }
        let e0 = expected_score(self.elo0);
        let e1 = expected_score(self.elo1);
        let s = wdl.score();
        let var = wdl.variance().max(0.25 / n as f64);
        (e1 - e0) * (2.0 * s - e0 - e1) * n as f64 / (2.0 * var)
    }

    /// Current decision.
    #[must_use]
    pub fn decision(&self, wdl: &Wdl) -> SprtDecision {
        let (lb, ub) = self.bounds();
        let llr = self.llr(wdl);
        if llr >= ub {
            SprtDecision::AcceptH1
        } else if llr <= lb {
            SprtDecision::AcceptH0
        } else {
            SprtDecision::Continue
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprtDecision {
    /// The engine is NOT better than elo0 — reject the patch.
    AcceptH0,
    /// The engine IS at least elo1 — accept the patch.
    AcceptH1,
    /// Keep playing.
    Continue,
}

impl std::fmt::Display for SprtDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SprtDecision::AcceptH0 => write!(f, "H0 accepted (no improvement)"),
            SprtDecision::AcceptH1 => write!(f, "H1 accepted (improvement confirmed)"),
            SprtDecision::Continue => write!(f, "continue"),
        }
    }
}

/// Report of a completed SPRT run.
#[derive(Debug, Clone)]
pub struct SprtReport {
    pub games: usize,
    pub wdl: Wdl,
    pub llr: f64,
    pub decision: SprtDecision,
    pub elo: f64,
}

impl SprtReport {
    pub fn print(&self) {
        println!("=== SPRT Report ===");
        println!(
            "Games: {}   WDL: {} - {} - {}",
            self.games, self.wdl.wins, self.wdl.draws, self.wdl.losses
        );
        println!("Score: {:.3}   Elo: {:+.1}", self.wdl.score(), self.elo);
        println!("LLR:   {:+.2}  ->  {}", self.llr, self.decision);
    }
}

/// Run games until SPRT decides or `cfg.games` are exhausted.
#[must_use]
pub fn run_sprt(cfg: &MatchConfig, sprt: &Sprt) -> SprtReport {
    let mut wdl = Wdl::default();
    let mut games = 0usize;
    for g in 0..cfg.games {
        let a_was_white = g % 2 == 0;
        let (white, black) = if a_was_white {
            (cfg.a.clone(), cfg.b.clone())
        } else {
            (cfg.b.clone(), cfg.a.clone())
        };
        let outcome = play_game_seeded(
            &white,
            &black,
            cfg.max_plies,
            cfg.opening_plies,
            cfg.opening_seed,
            g as u64,
        );
        let (w, d, l) = points_from_a(outcome.result, a_was_white);
        wdl.wins += w;
        wdl.draws += d;
        wdl.losses += l;
        games += 1;
        if let Some(cb) = cfg.on_game {
            cb(g, outcome.result, a_was_white);
        }
        if sprt.decision(&wdl) != SprtDecision::Continue {
            break;
        }
    }
    SprtReport {
        games,
        elo: wdl.elo(),
        llr: sprt.llr(&wdl),
        decision: sprt.decision(&wdl),
        wdl,
    }
}

// ============================================================
// Tests
// ============================================================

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

    fn close(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() < eps
    }

    #[test]
    fn expected_score_basics() {
        assert!(close(expected_score(0.0), 0.5, 1e-12));
        // +400 Elo → 10:1 odds
        assert!(close(expected_score(400.0), 10.0 / 11.0, 1e-9));
        // -400 Elo → 1:10 odds
        assert!(close(expected_score(-400.0), 1.0 / 11.0, 1e-9));
        // monotone increasing and antisymmetric
        for d in [50.0, 100.0, 250.0] {
            assert!(expected_score(d) > expected_score(0.0));
            assert!(close(expected_score(d) + expected_score(-d), 1.0, 1e-9));
        }
    }

    #[test]
    fn match_config_defaults_to_a_500_ply_cap() {
        assert_eq!(MatchConfig::default().max_plies, 500);
    }

    #[test]
    fn elo_from_score_is_inverse() {
        assert!(close(elo_from_score(0.5), 0.0, 1e-9));
        for d in [-300.0, -100.0, 0.0, 100.0, 300.0] {
            assert!(close(elo_from_score(expected_score(d)), d, 1e-6));
        }
        // saturates instead of panicking on degenerate scores
        assert!(elo_from_score(1.0) > 800.0);
        assert!(elo_from_score(0.0) < -800.0);
    }

    #[test]
    fn wdl_score_and_elo() {
        let w = Wdl {
            wins: 10,
            draws: 5,
            losses: 5,
        };
        assert_eq!(w.total(), 20);
        assert!(close(w.score(), 0.625, 1e-12));
        assert!(w.elo() > 0.0);
        assert!(close(
            w.variance(),
            10.0 / 20.0 + 0.25 * 5.0 / 20.0 - 0.625 * 0.625,
            1e-12
        ));
        let balanced = Wdl {
            wins: 5,
            draws: 10,
            losses: 5,
        };
        assert!(close(balanced.elo(), 0.0, 1e-9));
        // empty tally is well-defined
        let empty = Wdl::default();
        assert!(close(empty.score(), 0.5, 1e-12));
        assert_eq!(empty.elo_margin95(), 0.0);
    }

    #[test]
    fn confidence_interval_shrinks_and_centers() {
        let few = Wdl {
            wins: 6,
            draws: 2,
            losses: 2,
        };
        let many = Wdl {
            wins: 600,
            draws: 200,
            losses: 200,
        };
        assert!(many.elo_margin95() < few.elo_margin95());
        let (lo, hi) = many.elo_interval95();
        assert!(lo < many.elo() && many.elo() < hi);
        // degenerate outcomes don't produce NaN / infinity
        let all_wins = Wdl {
            wins: 100,
            draws: 0,
            losses: 0,
        };
        assert!(all_wins.elo_margin95().is_finite());
        let (lo, hi) = all_wins.elo_interval95();
        assert!(lo.is_finite() && hi.is_finite());
        assert!(all_wins.elo() > 0.0);
    }

    #[test]
    fn sprt_decisions() {
        let s = Sprt::default();
        // crushing loss → H0; crushing win → H1; too little data → continue.
        let lost_all = Wdl {
            wins: 0,
            draws: 0,
            losses: 30,
        };
        assert_eq!(s.decision(&lost_all), SprtDecision::AcceptH0);
        let won_all = Wdl {
            wins: 30,
            draws: 0,
            losses: 0,
        };
        assert_eq!(s.decision(&won_all), SprtDecision::AcceptH1);
        let even = Wdl {
            wins: 1,
            draws: 0,
            losses: 1,
        };
        assert_eq!(s.decision(&even), SprtDecision::Continue);
        // LLR is monotone in the score
        let weak = Wdl {
            wins: 4,
            draws: 2,
            losses: 4,
        };
        let strong = Wdl {
            wins: 6,
            draws: 2,
            losses: 2,
        };
        assert!(s.llr(&strong) > s.llr(&weak));
        // alpha = beta = 0.05 → symmetric bounds ±ln(19)
        let (lb, ub) = s.bounds();
        assert!(close(ub, 19f64.ln(), 1e-9));
        assert!(close(lb, -19f64.ln(), 1e-9));
        // no data → continue
        assert_eq!(s.decision(&Wdl::default()), SprtDecision::Continue);
    }

    #[test]
    fn points_from_a_mapping() {
        use GameResult::*;
        // A is White: WhiteWins = win for A; BlackWins = loss.
        assert_eq!(points_from_a(WhiteWins, true), (1, 0, 0));
        assert_eq!(points_from_a(BlackWins, true), (0, 0, 1));
        assert_eq!(points_from_a(Draw, true), (0, 1, 0));
        // A is Black: mirrored.
        assert_eq!(points_from_a(BlackWins, false), (1, 0, 0));
        assert_eq!(points_from_a(WhiteWins, false), (0, 0, 1));
        assert_eq!(points_from_a(Draw, false), (0, 1, 0));
    }

    #[test]
    fn play_game_returns_valid_outcome() {
        // `play_game` sets the process-wide evaluation backend from the config
        // (elo::apply_best), and this test compares two games move-for-move: run
        // alone (see crate::test_lock).
        let _serial = crate::test_lock::lock();
        let a = EngineConfig::depth(1);
        let b = EngineConfig::depth(1);
        let o = play_game(&a, &b, 6); // ply-capped at 6 → draw
        assert_eq!(o.result, GameResult::Draw);
        assert_eq!(o.plies, 6);
        // Keep the longer game bounded: this engine does not adjudicate
        // repetition, so an uncapped self-play game may never terminate.
        let o2 = play_game(&a, &b, 8);
        assert!(
            o2.plies > 6 && o2.plies <= 8,
            "bounded game should play past the first cap"
        );
    }

    #[test]
    fn play_game_with_smp_threads_respects_the_ply_cap() {
        // The SMP A/B path: one side configured with Lazy SMP workers must
        // produce normal moves and still terminate under the ply cap.
        // Same global-state concerns as play_game_returns_valid_outcome.
        let _serial = crate::test_lock::lock();
        assert_eq!(
            EngineConfig::default().threads,
            search::DEFAULT_THREADS,
            "single-threaded is the default; SMP must be opt-in"
        );
        let smp = EngineConfig {
            threads: 2,
            ..EngineConfig::depth(1)
        };
        let single = EngineConfig::depth(1);
        let o = play_game(&smp, &single, 4); // 1 thread vs 2 threads
        assert_eq!(
            o.result,
            GameResult::Draw,
            "the ply cap scores it as a draw"
        );
        assert_eq!(o.plies, 4, "every ply must produce a move");
    }

    #[test]
    fn match_smoke_and_alternation() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let cfg = MatchConfig {
            games: 2,
            a: EngineConfig::depth(1),
            b: EngineConfig::depth(1),
            max_plies: 4,
            ..MatchConfig::default()
        };
        let r = run_match(&cfg);
        assert_eq!(r.games, 2);
        assert_eq!(r.wdl.total(), 2);
        // every game ply-capped → all draws → 0 Elo exactly
        assert_eq!(r.wdl.draws, 2);
        assert!(r.elo.abs() < 1e-9);
        assert!(r.plies.iter().all(|&p| p == 4));
        assert!(r.margin95.is_finite());
    }

    #[test]
    fn match_callback_receives_every_game() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        fn cb(_g: usize, _r: GameResult, _a_white: bool) {
            COUNT.fetch_add(1, Ordering::SeqCst);
        }
        let _serial = crate::test_lock::lock();
        let cfg = MatchConfig {
            games: 3,
            a: EngineConfig::depth(1),
            b: EngineConfig::depth(1),
            max_plies: 2,
            on_game: Some(cb),
            ..MatchConfig::default()
        };
        let before = COUNT.load(Ordering::SeqCst);
        let r = run_match(&cfg);
        assert_eq!(r.games, 3);
        assert_eq!(COUNT.load(Ordering::SeqCst) - before, 3);
    }

    #[test]
    fn sprt_stops_early_on_trivial_results() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let cfg = MatchConfig {
            games: 200,
            a: EngineConfig::depth(1),
            b: EngineConfig::depth(1),
            max_plies: 2, // every game is a 2-ply draw → SPRT converges to H0 fast
            ..MatchConfig::default()
        };
        let r = run_sprt(&cfg, &Sprt::default());
        assert!(
            r.games < 200,
            "SPRT should stop early on all-draws, took {} games",
            r.games
        );
        assert_eq!(r.decision, SprtDecision::AcceptH0);
        assert_eq!(r.wdl.total(), r.games as u64);
    }

    #[test]
    fn randomized_openings_are_reproducible() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let cfg = |seed| MatchConfig {
            games: 3,
            a: EngineConfig::depth(1),
            b: EngineConfig::depth(1),
            max_plies: 24,
            opening_plies: 6,
            opening_seed: seed,
            on_game: None,
        };
        let r1 = run_match(&cfg(0xAB_CD_12_34));
        let r2 = run_match(&cfg(0xAB_CD_12_34));
        assert_eq!(r1.plies, r2.plies, "same seed must replay the same games");
        assert_eq!(r1.elo, r2.elo);
    }

    #[test]
    fn randomized_openings_diverge_by_seed() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        // The opening generator is the LCG inside `OpeningRng`, so the
        // divergence lives there: different seeds must pick different moves.
        let mut r1 = OpeningRng(1);
        let mut r2 = OpeningRng(2);
        let m1 = r1.below(4096);
        let m2 = r2.below(4096);
        assert_ne!(
            m1, m2,
            "different opening seeds must produce different opening moves"
        );
    }

    /// Guards the colour→seat mapping of `play_game_seeded`: the `white`
    /// config must play the White side (`side_to_move == WHITE == 1`) and
    /// the attribution in `points_from_a` must agree. The pre-fix bug
    /// applied the "white" config to the black side, silently inverting
    /// every decisive game's attribution (a depth-2-vs-depth-1 match
    /// reported 1-28-11 instead of 11-28-1).
    #[test]
    fn side_configs_follow_the_colour_constants() {
        let w = EngineConfig::depth(3);
        let b = EngineConfig::depth(1);
        // WHITE == 1, BLACK == 0 (types/constants.rs; also documented on
        // every `side_to_move`/`stm` field).
        assert_eq!(crate::types::BLACK, 0);
        assert_eq!(crate::types::WHITE, 1);
        assert!(
            std::ptr::eq(cfg_for_side(1, &w, &b), &raw const w),
            "white config plays White (stm 1)"
        );
        assert!(
            std::ptr::eq(cfg_for_side(0, &w, &b), &raw const b),
            "black config plays Black (stm 0)"
        );
        // Attribution: BlackWins with A on White is a LOSS for A.
        assert_eq!(points_from_a(GameResult::BlackWins, true), (0, 0, 1));
        assert_eq!(points_from_a(GameResult::WhiteWins, true), (1, 0, 0));
        assert_eq!(points_from_a(GameResult::BlackWins, false), (1, 0, 0));
        assert_eq!(points_from_a(GameResult::WhiteWins, false), (0, 0, 1));
        assert_eq!(points_from_a(GameResult::Draw, true), (0, 1, 0));
    }

    /// End-to-end check of the seat→config mapping (the bug that once made
    /// depth 2 vs depth 1 report 1-28-11 instead of 11-28-1).
    ///
    /// The old version asserted a *game result* from a 20 ms/move match, but
    /// Taikyoku's low-depth games are chaotic enough that a slow CI build could
    /// produce 2-0-6 in either direction. This version checks the actual
    /// mechanism instead: the side to move must search with the config passed
    /// for that colour (Black starts in shogi), using fixed node budgets so
    /// the moves are reproducible on every machine.
    #[test]
    fn seeded_match_assigns_each_config_to_its_colour() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let weak = EngineConfig {
            depth: 1,
            nodes: 5,
            time_ms: 0,
            ..EngineConfig::default()
        };
        let strong = EngineConfig {
            depth: 1,
            nodes: 5_000,
            time_ms: 0,
            ..EngineConfig::default()
        };

        let (_, moves) = play_game_seeded_moves(&weak, &strong, 2, 0, 0, 0);
        assert_eq!(moves.len(), 2, "two-ply game must record two moves");

        let mut board = Board::new();
        board.setup_initial();
        assert_eq!(
            board.side_to_move,
            crate::types::BLACK,
            "shogi starts with Black to move"
        );
        let expected_black = best_move_for(&strong, &mut board);
        assert_eq!(
            moves[0], expected_black,
            "the black config must play Black's first move"
        );
        board.apply_move(&expected_black);
        let expected_white = best_move_for(&weak, &mut board);
        assert_eq!(
            moves[1], expected_white,
            "the white config must play White's reply"
        );

        // Swapping the configs must swap who plays which colour. Without this
        // the test could pass while both sides silently used the same config.
        let (_, swapped) = play_game_seeded_moves(&strong, &weak, 2, 0, 0, 0);
        assert_ne!(
            moves[0], swapped[0],
            "the two configs must produce different first moves"
        );
        let mut board = Board::new();
        board.setup_initial();
        assert_eq!(swapped[0], best_move_for(&weak, &mut board));
        board.apply_move(&swapped[0]);
        assert_eq!(swapped[1], best_move_for(&strong, &mut board));
    }

    /// Search the move `cfg` would play in `board`, with the same searcher
    /// setup [`apply_best`] uses.
    fn best_move_for(cfg: &EngineConfig, board: &mut Board) -> Move {
        let mut searcher = search::Searcher::new();
        apply_best(board, cfg, &mut searcher).expect("a legal position must yield a move")
    }

    fn tiny_tournament(gauntlet: bool) -> TournamentConfig {
        TournamentConfig {
            engines: vec![
                TournamentEngine::new("a", EngineConfig::depth(1)),
                TournamentEngine::new("b", EngineConfig::depth(1)),
                TournamentEngine::new("c", EngineConfig::depth(1)),
            ],
            games_per_pair: 2,
            rounds: 1,
            gauntlet,
            max_plies: 4,
            opening_plies: 0,
            opening_seed: 1,
        }
    }

    #[test]
    fn tournament_round_robin_counts_every_game() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let r = run_tournament(&tiny_tournament(false));
        // 3 unordered pairs x 2 games.
        assert_eq!(r.games, 6);
        assert_eq!(r.standings.len(), 3);
        // Every game is counted from both engines' perspective.
        let counted: usize = r.standings.iter().map(|s| s.games).sum();
        assert_eq!(counted, 12);
        assert!(r.standings.iter().all(|s| (0.0..=1.0).contains(&s.score)));
        assert!(
            r.standings.windows(2).all(|w| w[0].score >= w[1].score),
            "standings must be sorted best-first"
        );
    }

    #[test]
    fn gauntlet_only_pairs_the_subject() {
        // See play_game_returns_valid_outcome: run alone (crate::test_lock).
        let _serial = crate::test_lock::lock();
        let r = run_tournament(&tiny_tournament(true));
        // Engine 0 plays each of the other two; the others never meet.
        assert_eq!(r.games, 4);
        for s in &r.standings {
            let expected = if s.name == "a" { 4 } else { 2 };
            assert_eq!(s.games, expected, "unexpected games for engine {}", s.name);
        }
    }

    #[test]
    fn tournament_needs_at_least_two_engines() {
        let cfg = TournamentConfig {
            engines: vec![TournamentEngine::new("solo", EngineConfig::depth(1))],
            ..TournamentConfig::default()
        };
        let r = run_tournament(&cfg);
        assert_eq!(r.games, 0);
        assert!(r.standings.is_empty());
    }
}
