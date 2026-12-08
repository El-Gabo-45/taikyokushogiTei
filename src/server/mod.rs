#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
#![allow(clippy::all)]
//! HTTP server + REST API for the Taikyoku Shogi engine.
//!
//! Enabled with the `server` feature. The module is part of the library (not
//! the binary) so the full router can be exercised by integration tests with
//! `tower::ServiceExt::oneshot` — no TCP port required.
//!
//! ```rust,no_run
//! # async fn demo() {
//! let app = taikyokushogi::server::build_router(taikyokushogi::server::new_state());
//! let listener = tokio::net::TcpListener::bind("127.0.0.1:8000").await.unwrap();
//! axum::serve(listener, app).await.unwrap();
//! # }
//! ```

pub mod handlers;
pub mod log;
pub mod types;

use axum::extract::{FromRequestParts, OriginalUri, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Mutex};
use tokio::sync::{Semaphore, broadcast};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;

use crate::{Board, Color, GameResult, Network};

use types::{BoardResponse, CellData, MoveData, SseEvent};

// ============================================================
// State
// ============================================================

/// What the server does with `/api/*` requests that carry no valid session
/// id while session mode is active ([`AppStateConfig::anon`],
/// `TAIKYOKU_ANON` in the env-driven builders).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnonPolicy {
    /// Mint a fresh session for the request: it is answered with a brand-new
    /// isolated game and the id is returned in the `taikyoku_session` cookie
    /// plus the `X-Session-Id` response header (clients just keep using it).
    /// The shared board stays untouched. This is the default so a public
    /// deployment can never hand its shared state to anonymous callers.
    /// Script-driven clients that ignore cookies mint a new session per
    /// request — prefer [`AnonPolicy::Error`] for such deployments.
    #[default]
    Auto,
    /// Reject the request with `400 {ok:false, error}`. Requests that do
    /// present a valid id (header, cookie or query parameter) work as usual.
    Error,
    /// Legacy behaviour: serve the request on the shared board (v1.0
    /// compatibility; opt in explicitly, e.g. behind an authenticating
    /// reverse proxy that injects ids).
    Shared,
}

impl AnonPolicy {
    /// Parse a policy name (`auto`, `error` or `shared`,
    /// case-insensitive). `None` for anything else.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "error" => Some(Self::Error),
            "shared" => Some(Self::Shared),
            _ => None,
        }
    }

    /// Canonical name of this policy (`TAIKYOKU_ANON` value).
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Error => "error",
            Self::Shared => "shared",
        }
    }
}

/// Configuration for [`AppState`] (env-driven builders fill it from the
/// `TAIKYOKU_*` variables; tests and embedders can set it explicitly).
#[derive(Debug, Clone, Default)]
pub struct AppStateConfig {
    /// Give every session id its own isolated [`GameState`] instead of the
    /// single shared board (`TAIKYOKU_SESSIONS` in the env-driven builders).
    pub sessions: bool,
    /// Maximum number of live session games before the least recently used
    /// one is evicted. `None` = default ([`DEFAULT_MAX_SESSIONS`]).
    pub max_sessions: Option<usize>,
    /// What id-less requests get in session mode ([`AnonPolicy`]; ignored
    /// when `sessions` is off). Default: [`AnonPolicy::Auto`].
    pub anon: AnonPolicy,
    /// Exact CORS origins to allow. Empty = mirror the request origin (the
    /// historical, permissive behaviour meant for local use).
    pub cors_origins: Vec<String>,
}

/// Default cap on the number of live session games.
pub const DEFAULT_MAX_SESSIONS: usize = 64;

/// Maximum accepted HTTP request body (128 KiB).
///
/// The largest legitimate payload is a full 36×36 TSFEN (~15 KiB even with
/// every promoted multi-letter piece), so 128 KiB leaves ample headroom while
/// stopping a client from streaming an unbounded body into `/api/load` or
/// `/api/position` and exhausting server memory. Requests over this limit get
/// a `413 Payload Too Large` from `RequestBodyLimitLayer`.
pub const MAX_BODY_BYTES: usize = 128 * 1024;

/// Maximum number of searches running at once across all sessions/games.
///
/// Each search runs on Tokio's blocking pool and burns CPU for up to
/// `MAX_TIME_MS`; without a cap, many concurrent `/api/ai-move` or
/// `/api/search` requests (e.g. 64 sessions) would saturate the pool and
/// starve every other endpoint. Excess requests wait briefly for a permit,
/// then get `429 Too Many Requests` instead of piling up.
pub const MAX_CONCURRENT_SEARCHES: usize = 4;

/// Shared application state.
///
/// Two modes:
///
/// - **shared** (default): one [`GameState`] per server process. Fine for
///   local play (default bind `127.0.0.1:8000`), but every visitor shares
///   the same board, move history and undo stack — not a multi-user demo.
/// - **sessions** (`TAIKYOKU_SESSIONS=1` or `taikyokushogi-server
///   --sessions`): clients that present a session id ([`SessionGame`] lists
///   where it can come from) each get their own isolated game, and the
///   session cap (`TAIKYOKU_MAX_SESSIONS`, default [`DEFAULT_MAX_SESSIONS`])
///   evicts the least recently used session games. Requests without a valid
///   id are handled according to the [`AnonPolicy`] (`TAIKYOKU_ANON`) — by
///   default they are given a fresh session, never the shared board.
pub struct AppState {
    /// The single game in shared mode; in session mode only used by the
    /// [`AnonPolicy::Shared`] legacy fallback.
    pub shared: Arc<Mutex<GameState>>,
    /// Per-session game slots, `None` in shared mode.
    sessions: Option<SessionMap>,
    /// Network attached to every game created by this state (survives
    /// `new game`, TSFEN loads and undo within each game).
    network: Option<Arc<Network>>,
    /// Exact CORS origins for [`build_router`] (empty = mirror request).
    pub cors_origins: Vec<String>,
    /// Bounds how many searches may run at once (CPU safety belt).
    pub search_permits: Arc<Semaphore>,
    /// Fan-out channel for Server-Sent Events: every state change broadcasts
    /// an `SseEvent` so subscribers of `/api/sse/state` get live updates
    /// without polling.
    pub sse_broadcaster: broadcast::Sender<crate::server::types::SseEvent>,
    /// Structured logs: stderr + ring buffer + optional JSONL file.
    pub logs: Arc<log::LogBuffer>,
}

impl AppState {
    /// The game a request with the given (optional) session id operates on.
    fn game_for(&self, session: Option<&str>) -> Arc<Mutex<GameState>> {
        match (&self.sessions, session) {
            (Some(map), Some(id)) => map.get_or_create(id, self.network.clone()),
            _ => Arc::clone(&self.shared),
        }
    }

    /// The anonymous-request policy in session mode. `Shared` when session
    /// mode is off (the policy never applies there).
    pub fn anon_policy(&self) -> AnonPolicy {
        match &self.sessions {
            Some(map) => map.anon,
            None => AnonPolicy::Shared,
        }
    }
}

/// Per-session game slots, active only in session mode.
struct SessionMap {
    games: Mutex<HashMap<String, SessionEntry>>,
    max: usize,
    /// Anonymous-request policy (`TAIKYOKU_ANON`).
    anon: AnonPolicy,
}

struct SessionEntry {
    game: Arc<Mutex<GameState>>,
    last_used: std::time::Instant,
}

impl SessionMap {
    /// Configured maximum number of live sessions.
    pub fn max(&self) -> usize {
        self.max
    }

    /// The caller's session game: reused when the id is known, otherwise
    /// created. At capacity the least recently used session is evicted (its
    /// next request simply starts a fresh game).
    fn get_or_create(&self, id: &str, net: Option<Arc<Network>>) -> Arc<Mutex<GameState>> {
        let now = std::time::Instant::now();
        let mut games = self
            .games
            .lock()
            .unwrap_or_else(|e| panic!("games mutex should not be poisoned: {e}"));
        if let Some(entry) = games.get_mut(id) {
            entry.last_used = now;
            return entry.game.clone();
        }
        if games.len() >= self.max {
            if let Some(oldest) = games
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone())
            {
                games.remove(&oldest);
            }
        }
        let game = Arc::new(Mutex::new(GameState::new_with_network(net)));
        games.insert(
            id.to_string(),
            SessionEntry {
                game: game.clone(),
                last_used: now,
            },
        );
        game
    }
}

/// Create the initial [`AppState`] used by [`build_router`] and [`run`]
/// (configuration comes from the `TAIKYOKU_*` environment variables).
#[must_use]
pub fn new_state() -> Arc<AppState> {
    new_state_with_network(None)
}

/// [`new_state`] with an NNUE network attached.
///
/// The network is stored in the game state (not just on the initial board) so
/// it survives `new game`, TSFEN loads and undo.
#[must_use]
/// # Panics
///
/// Panics on invalid internal state or arguments.
pub fn new_state_with_network(net: Option<Arc<Network>>) -> Arc<AppState> {
    // Invalid environment configuration must abort startup, never degrade the
    // CORS policy (same policy as the TAIKYOKU_NET/bind handling in `run`).
    let cors_origins = match cors_origins_env() {
        Ok(origins) => origins,
        Err(msg) => panic!("invalid TAIKYOKU_CORS_ORIGIN: {msg}"),
    };
    new_state_with_config(
        net,
        AppStateConfig {
            sessions: sessions_enabled(),
            max_sessions: max_sessions(),
            anon: anon_policy_env(),
            cors_origins,
        },
    )
}

/// [`new_state`] with fully explicit configuration (tests and embedders that
/// must not depend on the process environment).
///
/// # Panics
///
/// Panics when `TAIKYOKU_LOG_FILE` cannot be opened for appending.
#[must_use]
pub fn new_state_with_config(net: Option<Arc<Network>>, cfg: AppStateConfig) -> Arc<AppState> {
    let sessions = cfg.sessions.then(|| SessionMap {
        games: Mutex::new(HashMap::new()),
        max: cfg.max_sessions.unwrap_or(DEFAULT_MAX_SESSIONS).max(1),
        anon: cfg.anon,
    });
    Arc::new(AppState {
        shared: Arc::new(Mutex::new(GameState::new_with_network(net.clone()))),
        sessions,
        network: net,
        cors_origins: cfg.cors_origins,
        search_permits: Arc::new(Semaphore::new(MAX_CONCURRENT_SEARCHES)),
        // SSE broadcast channel: 256-slot buffer, slow subscribers are dropped
        // (they can reconnect — SSE is best-effort for live UI updates).
        sse_broadcaster: broadcast::channel(256).0,
        logs: Arc::new(
            log::LogBuffer::new(log_capacity(), log_file().as_deref())
                .unwrap_or_else(|e| panic!("cannot open TAIKYOKU_LOG_FILE: {e}")),
        ),
    })
}

/// Whether per-session games are requested: `TAIKYOKU_SESSIONS` set to a
/// truthy value (`1`, `true`, `on`, `yes` — case-insensitive).
#[must_use]
pub fn sessions_enabled() -> bool {
    match std::env::var("TAIKYOKU_SESSIONS") {
        Ok(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "on" | "yes"
        ),
        Err(_) => false,
    }
}

fn max_sessions() -> Option<usize> {
    std::env::var("TAIKYOKU_MAX_SESSIONS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0)
}

/// Anonymous-request policy for session mode from `TAIKYOKU_ANON`
/// (`auto` | `error` | `shared`). Unset or unrecognized values fall back to
/// the safe default [`AnonPolicy::Auto`].
#[must_use]
pub fn anon_policy_env() -> AnonPolicy {
    std::env::var("TAIKYOKU_ANON")
        .ok()
        .and_then(|v| AnonPolicy::parse(&v))
        .unwrap_or_default()
}

/// CORS origins from `TAIKYOKU_CORS_ORIGIN` (comma-separated). Unset or empty
/// means "no restriction": the layer mirrors the request origin (the
/// permissive default for local use). Every entry must be a valid origin
/// (`scheme://host[:port]`) — a malformed value is a fatal configuration
/// error, so a public deployment can never silently degrade to the permissive
/// default (the caller aborts startup on `Err`).
fn cors_origins_env() -> Result<Vec<String>, String> {
    let Some(raw) = std::env::var("TAIKYOKU_CORS_ORIGIN").ok() else {
        return Ok(Vec::new());
    };
    let mut origins = Vec::new();
    for entry in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        parse_cors_origin(entry)?;
        origins.push(entry.to_string());
    }
    Ok(origins)
}

/// Validate one CORS origin: `scheme://host[:port]` with an `http`/`https`
/// scheme and no path, query or fragment (CORS origins never carry one).
fn parse_cors_origin(origin: &str) -> Result<(), String> {
    let invalid = |why: &str| {
        format!(
            "invalid origin `{origin}` ({why}); expected \
             `scheme://host[:port]`, e.g. `https://example.com`"
        )
    };
    let Some((scheme, rest)) = origin.split_once("://") else {
        return Err(invalid("missing `scheme://` prefix"));
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(invalid("scheme must be http or https"));
    }
    if rest.is_empty() || rest.starts_with(':') {
        return Err(invalid("empty host"));
    }
    if rest.contains(['/', '?', '#']) {
        return Err(invalid("origins never contain a path, query or fragment"));
    }
    // Header values must be visible ASCII; this also covers spaces, tabs and
    // control bytes, which no origin contains.
    if origin.bytes().any(|b| !(0x21..=0x7E).contains(&b)) {
        return Err(invalid("only visible ASCII characters are allowed"));
    }
    Ok(())
}

// ============================================================
// Session routing
// ============================================================

/// Per-request handle to the caller's game: the shared board in shared mode,
/// the caller's own session game in session mode.
///
/// Handlers take this as an extractor. The session id is looked up in the
/// `X-Session-Id` header first, then the `taikyoku_session` cookie, then the
/// `?session=` query parameter. In session mode, requests without a valid id
/// are subject to the [`AnonPolicy`] (`TAIKYOKU_ANON`): by default the
/// sessions middleware mints a fresh session and injects it as a request
/// header, so this extractor keeps resolving it infallibly. Ids are limited
/// to `[A-Za-z0-9_-]{1,64}`.
#[derive(Clone)]
pub struct SessionGame(pub Arc<Mutex<GameState>>);

// axum 0.7 declares `FromRequestParts` through `#[async_trait]`, so the impl
// needs the same attribute (it desugars to a boxed-future signature).
#[async_trait::async_trait]
impl FromRequestParts<Arc<AppState>> for SessionGame {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &Arc<AppState>,
    ) -> Result<Self, Self::Rejection> {
        let id = session_id_from(&parts.headers, &parts.uri);
        Ok(SessionGame(state.game_for(id.as_deref())))
    }
}

/// Maximum accepted session id length (defensive cap on map keys).
const MAX_SESSION_ID_LEN: usize = 64;

/// Accept only sane session ids; anything else counts as "no id", so the
/// anonymous-request policy applies (this also rejects URL-encoded query
/// values instead of decoding them — ids are caller-chosen, never generated
/// by the server).
fn sanitize_session_id(raw: &str) -> Option<String> {
    let id = raw.trim();
    let ok = !id.is_empty()
        && id.len() <= MAX_SESSION_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then(|| id.to_string())
}

/// Extract the caller's session id, if any: `X-Session-Id` header first,
/// then the `taikyoku_session` cookie, then the `?session=` query parameter.
fn session_id_from(headers: &HeaderMap, uri: &Uri) -> Option<String> {
    if let Some(v) = headers.get("x-session-id").and_then(|v| v.to_str().ok()) {
        if let Some(id) = sanitize_session_id(v) {
            return Some(id);
        }
    }
    if let Some(cookies) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for pair in cookies.split(';') {
            if let Some(val) = pair.trim().strip_prefix("taikyoku_session=") {
                if let Some(id) = sanitize_session_id(val) {
                    return Some(id);
                }
            }
        }
    }
    if let Some(query) = uri.query() {
        for pair in query.split('&') {
            if let Some(val) = pair.strip_prefix("session=") {
                if let Some(id) = sanitize_session_id(val) {
                    return Some(id);
                }
            }
        }
    }
    None
}

/// Mint a fresh session id: `anon-` + 128 bits of randomness as hex. The
/// prefix marks it as server-issued and keeps it inside the accepted
/// charset (`[A-Za-z0-9_-]{1,64}`).
fn mint_session_id() -> String {
    let bytes: [u8; 16] = rand::random();
    let mut id = String::with_capacity(5 + 2 * bytes.len());
    id.push_str("anon-");
    for b in bytes {
        let _ = write!(id, "{b:02x}");
    }
    id
}

/// Authoritative game state behind the API mutex.
/// State captured before an undo so `forward` can restore it exactly.
#[derive(Clone)]
pub struct UndoSnapshot {
    pub board: Board,
    pub move_log: String,
    pub score: i32,
    pub half_move: u32,
    pub game_over: bool,
}

pub struct GameState {
    /// Undone states, oldest first; a new move clears them.
    pub future: Vec<UndoSnapshot>,
    /// Incremented on every state change (new, reset, load, move, undo).
    /// Lets the server detect stale positions when an AI search finishes
    /// after another request modified the board.
    pub version: u64,
    pub board: Board,
    pub move_log: Vec<String>,
    pub score_history: Vec<i32>,
    pub half_move: u32,
    pub game_over: bool,
    /// Network attached to every board created by this game (if any).
    network: Option<Arc<Network>>,
}

impl GameState {
    #[must_use]
    pub fn new() -> Self {
        Self::new_with_network(None)
    }

    #[must_use]
    pub fn new_with_network(net: Option<Arc<Network>>) -> Self {
        let mut board = Board::initial();
        board.set_network(net.clone());
        let score = board.material_score();
        GameState {
            version: 0,
            future: Vec::new(),
            board,
            move_log: Vec::new(),
            score_history: vec![score],
            half_move: 0,
            game_over: false,
            network: net,
        }
    }

    pub fn reset(&mut self) {
        let version = self.version.wrapping_add(1);
        let network = self.network.clone();
        *self = GameState::new_with_network(network);
        self.version = version;
    }

    /// Replace the board from a TSFEN/load operation. The move log restarts
    /// at the imported position (the TSFEN format has no move history).
    pub fn set_board(&mut self, mut board: Board) {
        board.set_network(self.network.clone());
        self.board = board;
        self.move_log.clear();
        self.score_history = vec![self.board.material_score()];
        self.half_move = (self.board.move_number() - 1) * 2
            + u32::from(self.board.side_to_move() == Color::White);
        self.game_over = self.board.game_result().is_some();
        self.version = self.version.wrapping_add(1);
    }
}

impl Default for GameState {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// Helpers shared by handlers
// ============================================================

/// Serialize the board for the client.
#[must_use]
pub fn board_to_response(state: &GameState) -> BoardResponse {
    let mut board_data = Vec::with_capacity(crate::BOARD_SIZE);
    for r in 0..crate::BOARD_SIZE {
        let mut row = Vec::with_capacity(crate::BOARD_SIZE);
        for c in 0..crate::BOARD_SIZE {
            match state.board.get(r, c) {
                Some(piece) => row.push(Some(CellData {
                    piece: piece.abbrev().to_string(),
                    color: u8::from(piece.color == Color::White),
                    name: piece.name().to_string(),
                    value: piece.value(),
                    is_royal: piece.is_royal(),
                })),
                None => row.push(None),
            }
        }
        board_data.push(row);
    }

    let result = state.board.game_result().map(|r| match r {
        GameResult::BlackWins => "black_wins".into(),
        GameResult::WhiteWins => "white_wins".into(),
        GameResult::Draw => "draw".into(),
    });

    BoardResponse {
        board: board_data,
        side_to_move: u8::from(state.board.side_to_move() == Color::White),
        move_number: state.board.move_number(),
        black_pieces: state.board.piece_count(Color::Black),
        white_pieces: state.board.piece_count(Color::White),
        game_result: result,
        version: state.version,
        tsfen: state.board.to_tsfen(),
        eval_score: state.board.evaluate(),
        material_score: state.board.material_score(),
        no_progress_plies: state.board.no_progress_plies(),
        repetition_count: state.board.repetition_count(),
        repetition_limit: crate::types::REPETITION_LIMIT,
        repetition_reached: state.board.repetition_reached(),
        mode: "human_vs_ai",
        move_log: state.move_log.clone(),
        score_history: state.score_history.clone(),
        game_over: state.game_over,
    }
}

/// Legal destinations for the piece on `(r, c)`. Empty when the square is
/// empty or holds a piece of the side *not* to move.
#[must_use]
pub fn get_moves_for_square(state: &GameState, r: usize, c: usize) -> Vec<MoveData> {
    let cell = state.board.get(r, c);
    match cell {
        Some(piece) if piece.color == state.board.side_to_move() => {}
        _ => return vec![],
    }

    let all_moves = state.board.legal_moves();
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for m in &all_moves {
        let from = m.from();
        if from.row == r && from.col == c {
            let to = m.to();
            let key = (to.row, to.col, m.is_promotion(), m.is_igui(), m.mid_sq());
            if seen.insert(key) {
                result.push(MoveData {
                    from: None,
                    to: [to.row, to.col],
                    promotion: m.is_promotion(),
                    is_igui: m.is_igui(),
                    captured: m.captured().map(std::string::ToString::to_string),
                    mid_sq: m.mid_sq(),
                });
            }
        }
    }
    result
}

/// Parameters for applying a coordinate move to [`GameState`].
#[derive(Clone, Copy)]
pub struct ApplyMoveArgs {
    pub fr: usize,
    pub fc: usize,
    pub tr: usize,
    pub tc: usize,
    pub promotion: bool,
    pub mid_sq: Option<usize>,
}

/// Apply a coordinate move if a matching legal move exists. Returns `false`
/// for coordinates that are out of bounds, empty, or not legal.
pub fn apply_move_to_board(state: &mut GameState, args: ApplyMoveArgs) -> bool {
    let ApplyMoveArgs {
        fr,
        fc,
        tr,
        tc,
        promotion,
        mid_sq,
    } = args;
    if fr >= crate::BOARD_SIZE
        || fc >= crate::BOARD_SIZE
        || tr >= crate::BOARD_SIZE
        || tc >= crate::BOARD_SIZE
    {
        return false;
    }

    let piece = match state.board.get(fr, fc) {
        Some(p) => p.abbrev().to_string(),
        None => return false,
    };
    let side = state.board.side_to_move().to_string();

    let from_sq = crate::BOARD_SIZE * fr + fc;
    let to_sq = crate::BOARD_SIZE * tr + tc;

    let legal_moves = state.board.legal_moves();
    for m in &legal_moves {
        let raw = m.raw();
        // For igui moves, `mid_sq` identifies which adjacent victim is
        // captured when from == to. Without it, several igui moves collide on
        // the same coordinates and the wrong one may be applied.
        let mid_match = mid_sq.is_none_or(|ms| raw.mid_sq as usize == ms);
        if raw.from_sq as usize == from_sq
            && raw.to_sq as usize == to_sq
            && m.is_promotion() == promotion
            && mid_match
        {
            state.board.apply(m);
            state.future.clear();
            record_move(
                state,
                crate::server::MoveRecord {
                    side: &side,
                    piece: &piece,
                    fr,
                    fc,
                    tr,
                    tc,
                    promotion,
                },
            );
            if state.board.game_result().is_some() {
                state.game_over = true;
            }
            return true;
        }
    }
    false
}

/// Metadata for recording an applied move in [`GameState`].
#[derive(Clone, Copy)]
pub struct MoveRecord<'a> {
    pub side: &'a str,
    pub piece: &'a str,
    pub fr: usize,
    pub fc: usize,
    pub tr: usize,
    pub tc: usize,
    pub promotion: bool,
}

/// Append a move to the log, refresh the material score history and bump the
/// state version. Must be called exactly once per applied move.
pub fn record_move(state: &mut GameState, rec: MoveRecord<'_>) {
    let MoveRecord {
        side,
        piece,
        fr,
        fc,
        tr,
        tc,
        promotion,
    } = rec;
    state.half_move += 1;
    let promo = if promotion { "+" } else { "" };
    state.move_log.push(format!(
        "{}. {}: {} ({},{})-({},{}){}",
        state.half_move, side, piece, fr, fc, tr, tc, promo
    ));
    state.score_history.push(state.board.material_score());
    state.version = state.version.wrapping_add(1);
}

/// Broadcast an SSE event to all `/api/sse/state` subscribers. Best-effort:
/// slow subscribers are dropped (channel is bounded at 256).
pub fn broadcast_sse(app: &Arc<AppState>, event: &crate::server::types::SseEvent) {
    let _ = app.sse_broadcaster.send(event.clone());
}

/// Build an `SseEvent` from the current game state.
pub fn sse_event(_app: &Arc<AppState>, state: &GameState, kind: &str, message: &str) -> SseEvent {
    let board = &state.board;
    SseEvent {
        event: kind.to_string(),
        version: state.version,
        tsfen: board.to_tsfen(),
        side_to_move: u8::from(board.side_to_move() == Color::White),
        repetition_count: board.repetition_count(),
        repetition_reached: board.repetition_reached(),
        game_over: state.game_over,
        message: message.to_string(),
    }
}

// ============================================================
// Router
// ============================================================

/// Build the complete application router (API + static frontend).
///
/// Public so integration tests and embedders can drive it without binding a
/// TCP socket.
pub fn build_router(state: Arc<AppState>) -> Router {
    let cors = cors_layer(&state.cors_origins);

    Router::new()
        // ── Game state & moves ──
        .route("/api/state", get(handlers::get_state))
        .route("/api/status", get(handlers::get_status))
        .route("/api/history", get(handlers::get_history))
        .route("/api/moves", get(handlers::get_moves))
        .route("/api/legal-moves", get(handlers::get_legal_moves))
        .route("/api/new-game", post(handlers::post_new_game))
        .route("/api/move", post(handlers::post_move))
        .route("/api/ai-move", post(handlers::post_ai_move))
        .route("/api/search", post(handlers::post_search))
        .route("/api/undo", post(handlers::post_undo))
        .route("/api/forward", post(handlers::post_forward))
        .route("/api/goto", post(handlers::post_goto))
        // ── Engine information ──
        .route("/api/health", get(handlers::get_health))
        .route("/api/engine-info", get(handlers::get_engine_info))
        .route("/api/debug", get(handlers::get_debug))
        .route("/api/evaluate", get(handlers::get_evaluate))
        .route("/api/perft", get(handlers::get_perft))
        .route("/api/pieces", get(handlers::get_pieces))
        .route("/api/piece-info/:abbrev", get(handlers::get_piece_info))
        // ── Position / persistence ──
        .route(
            "/api/position",
            get(handlers::get_position).post(handlers::post_position),
        )
        .route(
            "/api/save",
            get(handlers::get_save).post(handlers::post_save),
        )
        .route("/api/load", post(handlers::post_load))
        // Unknown /api/* paths get a JSON 404 instead of the SPA HTML.
        .route("/api/*rest", axum::routing::any(handlers::api_not_found))
        // ── Static frontend ──
        // ServeDir handles MIME types and confines serving to `web/dist`, so
        // nested Vite assets resolve and `..` cannot escape the directory.
        .nest_service("/assets", ServeDir::new(dist_dir().join("assets")))
        // Browser WASM package produced by `make pages` (future client-side
        // engine); harmless when the directory does not exist.
        .nest_service("/wasm", ServeDir::new(dist_dir().join("wasm")))
        .fallback(get(serve_frontend))
        .route("/api/ready", get(handlers::get_ready))
        .route("/api/gpu", get(handlers::get_gpu))
        // ── Observability ──
        .route("/api/logs", get(handlers::get_logs))
        .route("/api/config", get(handlers::get_config))
        // ── Repetition & SSE ──
        .route("/api/repetition", get(handlers::get_repetition))
        .route("/api/sse/state", get(handlers::sse_state))
        // Anonymous-request policy for `/api/*` while session mode is on.
        // CORS stays the outermost layer (added last): preflights carry no
        // session id, so they must be answered by CORS before the policy
        // applies, and every policy response still gets its CORS headers.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            sessions_middleware,
        ))
        // Safety belt: cap request bodies so a client cannot exhaust memory
        // with a multi-GB JSON payload on /api/position, /api/load, etc.
        // CORS is added last (outermost) so even a 413 carries CORS headers.
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(CompressionLayer::new())
        .layer(cors)
        // Outermost: security headers reach every response — API, static
        // assets, CORS preflights, 413s and session-policy rejections.
        .layer(middleware::from_fn(security_headers))
        // Absolute outermost: every response (including ones short-circuited
        // by an inner layer) carries a correlation id and is logged.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            request_context,
        ))
        .with_state(state)
}

/// Maximum length of a caller-supplied `X-Request-Id`.
const MAX_REQUEST_ID_LEN: usize = 64;

/// Assign a correlation id to every request, echo it in the response, and log
/// method/path/status/duration. A client-supplied `X-Request-Id` (sane charset
/// and length) is preserved so logs can be correlated across proxy and client.
async fn request_context(State(app): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .filter(|s| {
            !s.is_empty()
                && s.len() <= MAX_REQUEST_ID_LEN
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
        .map_or_else(
            || format!("req-{:016x}", rand::random::<u64>()),
            str::to_owned,
        );

    let method = req.method().clone();
    let path = req.uri().path().to_owned();
    let started = std::time::Instant::now();

    let mut res = next.run(req).await;
    let status = res.status();
    if let Ok(v) = HeaderValue::from_str(&id) {
        res.headers_mut()
            .insert(HeaderName::from_static("x-request-id"), v);
    }
    let elapsed = started.elapsed().as_millis();
    let level = if status.is_server_error() {
        log::LogLevel::Error
    } else if status.is_client_error() {
        log::LogLevel::Warn
    } else {
        log::LogLevel::Info
    };
    app.logs.record(
        level,
        &id,
        "http",
        format!("{method} {path} -> {} ({elapsed}ms)", status.as_u16()),
    );
    res
}

/// Add baseline security headers to every response.
///
/// - `X-Content-Type-Options: nosniff` prevents MIME sniffing of the static
///   assets and JSON (a JS file served as `text/plain` cannot be executed).
/// - `X-Frame-Options: DENY` stops the UI being framed for clickjacking.
/// - `Referrer-Policy: no-referrer` keeps session ids out of the `Referer`
///   header when the UI links elsewhere (ids travel in `X-Session-Id`, but
///   belt-and-braces).
/// - `Permissions-Policy` disables powerful browser features the app does not
///   use (camera, microphone, geolocation, payment, USB).
async fn security_headers(req: Request, next: Next) -> Response {
    // Capture the path before moving the request into `next`.
    let is_api = req.uri().path().starts_with("/api/");
    let is_asset = req.uri().path().starts_with("/assets/");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    // Dynamic API responses must never be cached (game state changes on every
    // move). Vite emits content-hashed asset names, so those can be cached
    // forever; the SPA shell (index.html) stays revalidated by the browser.
    if is_api {
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store, no-cache, must-revalidate"),
        );
    } else if is_asset {
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static(
            "camera=(), microphone=(), geolocation=(), payment=(), usb=(), autoplay=()",
        ),
    );
    res
}

/// CORS policy: mirrors the request origin by default (permissive, meant
/// for local use). A non-empty origin list restricts responses to those
/// exact origins instead — recommended together with session mode for
/// public deployments (`TAIKYOKU_CORS_ORIGIN`, comma-separated).
///
/// Environment origins are validated in [`cors_origins_env`] (a malformed
/// value aborts startup), so the `mirror_request` fallback below is only
/// reached when *no* origin was configured. Explicit configs (tests and
/// embedders) are trusted: an entry that still fails to parse is skipped.
fn cors_layer(origins: &[String]) -> CorsLayer {
    let parsed: Vec<HeaderValue> = origins.iter().filter_map(|o| o.parse().ok()).collect();
    let allow_origin = if parsed.is_empty() {
        AllowOrigin::mirror_request()
    } else {
        AllowOrigin::list(parsed)
    };
    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any)
        // Preflights are identical for 10 minutes; let the browser cache them
        // instead of sending OPTIONS before every POST.
        .max_age(std::time::Duration::from_secs(600))
}

/// Session-mode middleware: applies the [`AnonPolicy`] to `/api/*` requests
/// that carry no valid session id (see [`SessionGame`] for where ids come
/// from). Static assets are passed through untouched, so loading the
/// frontend never mints cookies.
async fn sessions_middleware(
    State(app): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    // The policy only exists in session mode, and only game endpoints use
    // games. Liveness/readiness probes must work without a session id, or a
    // load balancer / container orchestrator would see a 400 and kill a
    // perfectly healthy instance.
    let path = req.uri().path();
    if app.sessions.is_none()
        || !path.starts_with("/api/")
        || matches!(
            path,
            "/api/health"
                | "/api/ready"
                | "/api/gpu"
                | "/api/logs"
                | "/api/config"
                | "/api/debug"
                | "/api/repetition"
                | "/api/sse/state"
        )
    {
        return next.run(req).await;
    }

    let (mut parts, body) = req.into_parts();
    if session_id_from(&parts.headers, &parts.uri).is_some() {
        return next.run(Request::from_parts(parts, body)).await;
    }

    match app.anon_policy() {
        // v1.0 behaviour, explicit opt-in: id-less requests operate on the
        // shared board.
        AnonPolicy::Shared => next.run(Request::from_parts(parts, body)).await,
        // Public deployments: refuse to touch shared state.
        AnonPolicy::Error => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false,
                "error": "missing or invalid session id: send the X-Session-Id \
                          header, the taikyoku_session cookie or a ?session= \
                          query parameter"
            })),
        )
            .into_response(),
        // Default: give the caller a brand-new isolated game. The minted id
        // is injected as a request header (so [`SessionGame`] resolves it)
        // and returned as a cookie + response header for future calls.
        AnonPolicy::Auto => {
            let fresh = mint_session_id();
            parts.headers.insert(
                "x-session-id",
                HeaderValue::from_str(&fresh).unwrap_or_else(|e| panic!("minted id is ASCII: {e}")),
            );
            let mut res = next.run(Request::from_parts(parts, body)).await;
            let cookie = format!("taikyoku_session={fresh}; Path=/; SameSite=Lax");
            res.headers_mut().append(
                header::SET_COOKIE,
                HeaderValue::from_str(&cookie)
                    .unwrap_or_else(|e| panic!("cookie with minted ASCII id: {e}")),
            );
            res.headers_mut().insert(
                "x-session-id",
                HeaderValue::from_str(&fresh).unwrap_or_else(|e| panic!("minted id is ASCII: {e}")),
            );
            res
        }
    }
}

/// Entries kept in the in-memory log ring (`TAIKYOKU_LOG_CAPACITY`).
#[must_use]
pub fn log_capacity() -> usize {
    std::env::var("TAIKYOKU_LOG_CAPACITY")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(256)
        .clamp(1, 4096)
}

/// Optional JSONL log file (`TAIKYOKU_LOG_FILE`).
pub fn log_file() -> Option<std::path::PathBuf> {
    std::env::var("TAIKYOKU_LOG_FILE")
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty() && !matches!(v.as_str(), "none" | "off"))
        .map(std::path::PathBuf::from)
}

/// Directory holding the built frontend (`TAIKYOKU_DIST` overrides).
pub fn dist_dir() -> std::path::PathBuf {
    std::env::var("TAIKYOKU_DIST").map_or_else(
        |_| std::path::PathBuf::from("web/dist"),
        std::path::PathBuf::from,
    )
}

/// Serve a real static file when present (e.g. `wasm-demo.html`), otherwise
/// fall back to `index.html` for SPA routes.
async fn serve_frontend(OriginalUri(uri): OriginalUri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if !path.is_empty() && !path.contains("..") {
        let candidate = dist_dir().join(path);
        if candidate.is_file() {
            if let Ok(bytes) = tokio::fs::read(&candidate).await {
                let mime = match candidate.extension().and_then(|e| e.to_str()) {
                    Some("html") => "text/html; charset=utf-8",
                    Some("js") => "text/javascript; charset=utf-8",
                    Some("css") => "text/css; charset=utf-8",
                    Some("wasm") => "application/wasm",
                    Some("json") => "application/json",
                    Some("svg") => "image/svg+xml",
                    _ => "application/octet-stream",
                };
                return (
                    [(header::CONTENT_TYPE, HeaderValue::from_static(mime))],
                    bytes,
                )
                    .into_response();
            }
        }
    }
    let index = dist_dir().join("index.html");
    let content = tokio::fs::read_to_string(&index).await.unwrap_or_else(|_| {
        "<html><body><h1>Frontend not built</h1><p>Run: cd web && npm install && npm run build</p></body></html>"
            .to_string()
    });
    (
        [(
            header::CONTENT_TYPE,
            HeaderValue::from_static("text/html; charset=utf-8"),
        )],
        content,
    )
        .into_response()
}

// ============================================================
// Run
// ============================================================

/// Start the HTTP server. Bind address defaults to `127.0.0.1:8000` and can
/// be overridden with `TAIKYOKU_BIND`. Set `TAIKYOKU_NET` to a `.tkn` or
/// zstd-compressed `.tkn.zst` file to evaluate with NNUE, or to `none` for the
/// hand-crafted evaluator. Set `TAIKYOKU_SESSIONS=1` to give every visitor
/// an isolated game instead of one shared board (see [`AppState`]), with
/// `TAIKYOKU_MAX_SESSIONS` capping the live games, `TAIKYOKU_CORS_ORIGIN`
/// restricting the CORS policy to exact origins (a malformed value aborts
/// startup) and `TAIKYOKU_ANON` choosing
/// what id-less `/api/*` requests get (default `auto`: a fresh session).
/// # Panics
///
/// Panics on invalid internal state or arguments.
pub async fn run() {
    let net = match std::env::var("TAIKYOKU_NET")
        .ok()
        .map(|p| p.trim().to_string())
    {
        Some(path) if !path.is_empty() && !matches!(path.as_str(), "none" | "off" | "classic") => {
            match Network::load(&path) {
                Ok(net) => {
                    println!("NNUE network: {path}");
                    Some(Arc::new(net))
                }
                Err(e) => panic!("cannot load NNUE network `{path}`: {e}"),
            }
        }
        _ => None,
    };
    run_with_network(net).await;
}

/// [`run`] with an already-loaded network (useful for embedders and tests).
/// # Panics
///
/// Panics on invalid internal state or arguments.
pub async fn run_with_network(net: Option<Arc<Network>>) {
    let bind_addr = std::env::var("TAIKYOKU_BIND").unwrap_or_else(|_| "127.0.0.1:8000".to_string());
    let listener = tokio::net::TcpListener::bind(&bind_addr)
        .await
        .unwrap_or_else(|e| panic!("cannot bind {bind_addr}: {e}"));
    println!("Taikyoku Shogi Server listening on http://{bind_addr}");
    if sessions_enabled() {
        let anon = anon_policy_env();
        println!(
            "Session mode: every visitor gets an isolated game (TAIKYOKU_SESSIONS=1, cap {})",
            max_sessions().unwrap_or(DEFAULT_MAX_SESSIONS)
        );
        println!(
            "Anonymous /api requests: {} — {}",
            anon.as_str(),
            match anon {
                AnonPolicy::Auto => "a fresh session is minted (cookie + X-Session-Id)",
                AnonPolicy::Error => "rejected with HTTP 400",
                AnonPolicy::Shared => "served on the shared board (legacy)",
            }
        );
    }
    axum::serve(listener, build_router(new_state_with_network(net)))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap_or_else(|e| panic!("server should start successfully: {e}"));
}

/// Resolve on Ctrl+C (SIGINT) or SIGTERM so `axum::serve` can drain in-flight
/// requests instead of dropping connections mid-search. Useful in containers,
/// where the orchestrator stops a process with SIGTERM.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .unwrap_or_else(|e| panic!("failed to install Ctrl+C handler: {e}"));
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .unwrap_or_else(|e| panic!("failed to install SIGTERM handler: {e}"))
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    println!("Shutdown signal received — draining in-flight requests...");
}

#[cfg(test)]
mod cors_config_tests {
    use super::*;

    #[test]
    fn cors_origin_parser_accepts_valid_origins() {
        for good in [
            "https://example.com",
            "http://localhost:8000",
            "http://127.0.0.1",
            "HTTPS://Example.com:443",
        ] {
            assert!(parse_cors_origin(good).is_ok(), "`{good}` must be accepted");
        }
    }

    #[test]
    fn cors_origin_parser_rejects_malformed_values() {
        for bad in [
            "example.com",
            "//example.com",
            "ftp://example.com",
            "https://",
            "https://:8443",
            "https://example.com/",
            "https://example.com/path",
            "https://example.com?x=1",
            "https://example.com#frag",
            "https://exa mple.com",
            "https://example.com ",
            "",
        ] {
            assert!(parse_cors_origin(bad).is_err(), "`{bad}` must be rejected");
        }
    }

    #[test]
    fn cors_env_reports_the_offending_entry() {
        // The error must point at the malformed entry, not drop it silently.
        let err = parse_cors_origin("htp:/oops").unwrap_err();
        assert!(err.contains("htp:/oops"), "error names the entry: {err}");
    }
}
