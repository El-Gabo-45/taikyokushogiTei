use axum::Json;
use axum::extract::State;
use std::sync::{Arc, Mutex};

use super::{
    ApiError, DEFAULT_TIME_MS, MAX_DEPTH, MAX_NODES, MAX_TIME_MS, RANDOM_DEPTH,
    SEARCH_PERMIT_WAIT_MS, SessionGame, coords_of, failed_move_response, move_to_data,
};
use crate::server::types::{
    AiMoveBody, LastMoveData, MoveResponse, SearchBody, SearchResponse, SearchStats,
};
use crate::server::{GameState as ServerGameState, record_move};
use crate::{Board, Move as EngineMove};

fn snapshot_for_search(game: &Arc<Mutex<ServerGameState>>) -> Result<(Board, u64), ApiError> {
    let state = game
        .lock()
        .unwrap_or_else(|e| panic!("game mutex should not be poisoned: {e}"));
    if state.game_over {
        return Err(ApiError::conflict("Game is over"));
    }
    Ok((state.board.clone(), state.version))
}

/// Per-call depth/time/node semantics (finite, clamped) and the resulting
/// search telemetry, shared by ai-move (applies) and search (analysis).
fn search_plan(
    body_depth: Option<u32>,
    body_time: Option<u64>,
    body_nodes: Option<u64>,
    skill: Option<u32>,
) -> (u32, u64, u64) {
    let mut depth = body_depth.unwrap_or(3).min(MAX_DEPTH);
    let time = body_time.unwrap_or(DEFAULT_TIME_MS).min(MAX_TIME_MS);
    let mut nodes = body_nodes.unwrap_or(0).min(MAX_NODES);
    // A difficulty preset is the fallback: explicit nodes/depth always win.
    if let Some(level) = skill {
        let level = level.min(20);
        if body_nodes.is_none() {
            nodes = crate::search::params::skill_node_limit(level).min(MAX_NODES);
        }
        if body_depth.is_none() {
            depth = depth.min(crate::search::params::skill_depth_limit(level));
        }
    }
    (depth, time, nodes)
}

/// What a search produced: the chosen move (if any) plus engine telemetry.
struct SearchOutcome {
    best_move: Option<EngineMove>,
    score: i32,
    nodes: u64,
    time_ms: u64,
    hashfull: u16,
    no_moves: bool,
    /// Best move at each completed depth.
    pv: Vec<EngineMove>,
    /// Highest-scoring root moves (move, score).
    root_moves: Vec<(EngineMove, i32)>,
}

/// Run the search on the blocking pool. `depth == RANDOM_DEPTH` picks a
/// uniformly random legal move instead of running alphabeta.
///
/// A shared semaphore caps how many searches run at once. Callers wait up to
/// `SEARCH_PERMIT_WAIT_MS` for a slot, then get `429` rather than piling up
/// CPU-bound work that would starve the async executor.
async fn execute_search(
    snapshot: Board,
    depth: u32,
    time_limit: u64,
    nodes_limit: u64,
    permits: std::sync::Arc<tokio::sync::Semaphore>,
    logs: std::sync::Arc<crate::server::log::LogBuffer>,
) -> Result<SearchOutcome, ApiError> {
    let permit = tokio::time::timeout(
        std::time::Duration::from_millis(SEARCH_PERMIT_WAIT_MS),
        permits.acquire_owned(),
    )
    .await
    .map_err(|_| ApiError::too_many_requests("search queue full — retry shortly"))?
    .map_err(|_| ApiError::too_many_requests("search service unavailable"))?;

    Ok(tokio::task::spawn_blocking(move || {
        // Keep the permit alive for the whole search.
        let _permit = permit;
        let started = std::time::Instant::now();
        let mut board = snapshot;
        if depth == RANDOM_DEPTH {
            let mv = board.random_move();
            SearchOutcome {
                best_move: mv,
                score: 0,
                nodes: 0,
                time_ms: started.elapsed().as_millis() as u64,
                hashfull: crate::hashfull(),
                no_moves: mv.is_none(),
                pv: Vec::new(),
                root_moves: Vec::new(),
            }
        } else {
            let mut pv = Vec::new();
            // The default searcher is thread-local, so setting the budget here
            // only affects this blocking-pool thread; clear it afterwards so a
            // later unlimited request on the same thread is not capped.
            crate::search::set_node_limit(nodes_limit);
            let r = board.search_with_callback(depth, time_limit, |info| {
                if let Some(mv) = info.best_move {
                    pv.push(mv);
                }
            });
            crate::search::set_node_limit(0);
            let root_moves = crate::root_candidates(5);
            SearchOutcome {
                best_move: r.best_move,
                score: r.score,
                nodes: r.nodes,
                time_ms: r.time_ms,
                hashfull: crate::hashfull(),
                no_moves: r.best_move.is_none(),
                pv,
                root_moves,
            }
        }
    })
    .await
    .unwrap_or_else(|e| {
        logs.error("search", format!("spawn_blocking join error: {e}"));
        SearchOutcome {
            best_move: None,
            score: 0,
            nodes: 0,
            time_ms: 0,
            hashfull: 0,
            no_moves: false,
            pv: Vec::new(),
            root_moves: Vec::new(),
        }
    }))
}

/// How long a caller waits for a search permit before getting a 429.

// ============================================================
// POST /api/ai-move — search and apply for the side to move
// ============================================================

/// # Panics
///
/// Panics if the game mutex is poisoned.
/// # Errors
///
/// Returns an error for invalid input or conflicting game state.
/// A search with no move is either a terminal position (game over) or a
/// search that stopped before depth 1 completed (just a failed move).
fn no_moves_outcome(game: &Arc<Mutex<ServerGameState>>) -> Result<Json<MoveResponse>, ApiError> {
    let mut state = game
        .lock()
        .unwrap_or_else(|e| panic!("game mutex should not be poisoned: {e}"));
    if state.board.legal_moves().is_empty() {
        state.game_over = true;
        return Err(ApiError::conflict("No legal moves"));
    }
    Ok(failed_move_response(
        "Search produced no move (time limit reached before completing depth 1?)",
    ))
}

/// # Panics
///
/// Panics if the game mutex is poisoned.
/// # Errors
///
/// Returns a JSON error on a terminal position, a failed search, or when the
/// board changed while the AI was thinking.
fn apply_ai_outcome(
    app: &Arc<crate::server::AppState>,
    game: &Arc<Mutex<crate::server::GameState>>,
    outcome: &SearchOutcome,
    snapshot_version: u64,
    depth: u32,
) -> Result<Json<MoveResponse>, ApiError> {
    let Some(mv) = outcome.best_move else {
        return Err(ApiError::conflict("Search task failed"));
    };
    let (fr, fc, tr, tc, promotion, mid_sq) = coords_of(&mv);
    let mut state = game
        .lock()
        .unwrap_or_else(|e| panic!("game mutex should not be poisoned: {e}"));
    if state.version != snapshot_version {
        return Ok(failed_move_response(
            "Board changed while computing AI move",
        ));
    }
    if state.game_over {
        return Ok(failed_move_response("Game is over"));
    }
    let stm = state.board.side_to_move();
    let piece_at_from = state.board.get(fr, fc);
    if !piece_at_from.is_some_and(|p| p.color == stm) {
        return Ok(failed_move_response("AI move is not for the side to move"));
    }
    let piece = piece_at_from.map_or("?".into(), |p| p.abbrev().to_string());
    let side = stm.to_string();
    if let Err(e) = state
        .board
        .apply_by_coord((fr, fc), (tr, tc), promotion, mid_sq)
    {
        return Ok(failed_move_response(format!(
            "AI move could not be applied: {e}"
        )));
    }
    record_move(
        &mut state,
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
    crate::server::broadcast_sse(
        app,
        &crate::server::sse_event(app, &state, "ai-move", "AI move applied"),
    );
    let resp = crate::server::board_to_response(&state);
    Ok(Json(MoveResponse {
        ok: true,
        error: None,
        board: Some(resp),
        last_move: Some(LastMoveData {
            from: [fr, fc],
            to: [tr, tc],
        }),
        search: Some(SearchStats {
            depth,
            score: outcome.score,
            nodes: outcome.nodes,
            time_ms: outcome.time_ms,
            hashfull: outcome.hashfull,
        }),
    }))
}

/// # Panics
///
/// Panics if the game mutex is poisoned.
/// # Errors
///
/// Returns a JSON error on a terminal position, a failed search, or when the
/// board changed while the AI was thinking.
pub async fn post_ai_move(
    State(app): State<Arc<crate::server::AppState>>,
    SessionGame(game): SessionGame,
    Json(body): Json<AiMoveBody>,
) -> Result<Json<MoveResponse>, ApiError> {
    let (depth, time_limit, nodes_limit) =
        search_plan(body.depth, body.time_limit, body.nodes, body.skill);
    let (snapshot, snapshot_version) = snapshot_for_search(&game)?;
    let outcome = execute_search(
        snapshot,
        depth,
        time_limit,
        nodes_limit,
        app.search_permits.clone(),
        app.logs.clone(),
    )
    .await?;
    if outcome.no_moves {
        return no_moves_outcome(&game);
    }
    apply_ai_outcome(&app, &game, &outcome, snapshot_version, depth)
}

// ============================================================
// POST /api/search — pure analysis, board is never mutated
// ============================================================

/// # Errors
///
/// Returns an error for invalid input or conflicting game state.
pub async fn post_search(
    State(app): State<Arc<crate::server::AppState>>,
    SessionGame(game): SessionGame,
    Json(body): Json<SearchBody>,
) -> Result<Json<SearchResponse>, ApiError> {
    let (depth, time_limit, nodes_limit) =
        search_plan(body.depth, body.time_limit, body.nodes, body.skill);

    let (snapshot, _) = snapshot_for_search(&game)?;
    let tsfen_of_snapshot = snapshot.to_tsfen();

    let outcome = execute_search(
        snapshot,
        depth,
        time_limit,
        nodes_limit,
        app.search_permits.clone(),
        app.logs.clone(),
    )
    .await?;

    Ok(Json(SearchResponse {
        ok: outcome.best_move.is_some(),
        best_move: outcome.best_move.as_ref().map(|m| move_to_data(m, true)),
        score: outcome.score,
        nodes: outcome.nodes,
        time_ms: outcome.time_ms,
        depth,
        hashfull: outcome.hashfull,
        pv: outcome.pv.iter().map(|m| move_to_data(m, true)).collect(),
        root_moves: outcome
            .root_moves
            .iter()
            .map(|(m, score)| crate::server::types::RootMoveInfo {
                mv: move_to_data(m, true),
                score: *score,
            })
            .collect(),
        tsfen: tsfen_of_snapshot,
    }))
}

// ============================================================
// POST /api/undo — revert N plies (default 1)
// ============================================================
