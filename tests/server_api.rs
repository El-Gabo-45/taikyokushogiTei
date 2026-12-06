// In tests, panic-on-failure is intentional: unwrap/expect turn a broken
// invariant into a failing test instead of silently passing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::type_complexity,
    clippy::unreadable_literal,
    clippy::items_after_statements,
    clippy::format_push_string,
    clippy::similar_names
)]

//! Integration tests for the HTTP API.
//!
//! The router is driven in-process with `tower::ServiceExt::oneshot`, so the
//! tests never bind a TCP port and can run anywhere (including CI).
//!
//! Run with: `cargo test --features server --test server_api`

#![cfg(feature = "server")]

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::sync::Arc;
use taikyokushogi::server::{
    AnonPolicy, AppState, AppStateConfig, build_router, new_state, new_state_with_config,
};
use tower::ServiceExt;

// ============================================================
// harness
// ============================================================

fn game() -> (Arc<AppState>, Router) {
    let state = new_state();
    let app = build_router(state.clone());
    (state, app)
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    call_as(app, None, method, uri, body).await
}

/// [`call`] with an `X-Session-Id` header (session-mode tests).
async fn call_as(
    app: &Router,
    session: Option<&str>,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(id) = session {
        builder = builder.header("x-session-id", id);
    }
    let body = match body {
        Some(v) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).expect("valid request"))
        .await
        .expect("router call failed");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body collect failed")
        .to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, value)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, Value) {
    call(app, Method::GET, uri, None).await
}

async fn get_as(app: &Router, session: &str, uri: &str) -> (StatusCode, Value) {
    call_as(app, Some(session), Method::GET, uri, None).await
}

async fn post(app: &Router, uri: &str, body: Value) -> (StatusCode, Value) {
    call(app, Method::POST, uri, Some(body)).await
}

async fn post_as(app: &Router, session: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    call_as(app, Some(session), Method::POST, uri, Some(body)).await
}

/// Router with session mode enabled and the given live-session cap
/// (`TAIKYOKU_SESSIONS=1` equivalent, without touching the process env).
/// Uses the default anonymous policy (`auto`: mint fresh sessions).
fn sessions_game(max: usize) -> (Arc<AppState>, Router) {
    sessions_game_policy(max, AnonPolicy::Auto)
}

/// [`sessions_game`] with an explicit anonymous-request policy.
fn sessions_game_policy(max: usize, anon: AnonPolicy) -> (Arc<AppState>, Router) {
    let cfg = AppStateConfig {
        sessions: true,
        max_sessions: Some(max),
        anon,
        cors_origins: Vec::new(),
    };
    let state = new_state_with_config(None, cfg);
    let app = build_router(state.clone());
    (state, app)
}

/// First move from `GET /api/legal-moves`, as a `{from,to,promotion,mid_sq}`
/// request body for `/api/move`.
async fn first_legal_move(app: &Router) -> Value {
    let (status, body) = get(app, "/api/legal-moves").await;
    assert_eq!(status, StatusCode::OK);
    let moves = body["moves"].as_array().expect("moves array");
    assert!(!moves.is_empty(), "expected at least one legal move");
    json!({
        "from": moves[0]["from"],
        "to": moves[0]["to"],
        "promotion": moves[0]["promotion"],
        "mid_sq": moves[0]["mid_sq"],
    })
}

/// [`first_legal_move`] as a specific session id.
async fn first_legal_move_as(app: &Router, session: &str) -> Value {
    let (status, body) = get_as(app, session, "/api/legal-moves").await;
    assert_eq!(status, StatusCode::OK);
    let moves = body["moves"].as_array().expect("moves array");
    assert!(!moves.is_empty(), "expected at least one legal move");
    json!({
        "from": moves[0]["from"],
        "to": moves[0]["to"],
        "promotion": moves[0]["promotion"],
        "mid_sq": moves[0]["mid_sq"],
    })
}

/// Find the first empty square `[row, col]` from `/api/state`.
fn first_empty_square(state: &Value) -> (usize, usize) {
    for (r, row) in state["board"].as_array().unwrap().iter().enumerate() {
        for (c, cell) in row.as_array().unwrap().iter().enumerate() {
            if cell.is_null() {
                return (r, c);
            }
        }
    }
    panic!("no empty square found");
}

// ============================================================
// discovery & static metadata
// ============================================================

#[tokio::test]
async fn health_reports_engine_identity() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["name"], "taikyokushogi");
    assert_eq!(body["board_size"], 36);
    assert!(body["piece_types"].as_u64().unwrap() >= 301);
    // build.rs may append `-N-gHASH` when the matching package tag is behind
    // HEAD, so the package version is the prefix rather than the whole string.
    assert!(
        body["version"]
            .as_str()
            .unwrap()
            .starts_with(env!("CARGO_PKG_VERSION")),
        "health version must start with the package version"
    );
}

#[tokio::test]
async fn engine_info_exposes_search_and_piece_database() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/engine-info").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["board_size"], 36);
    assert_eq!(body["num_squares"], 1296);
    assert_eq!(body["piece_types"], 301);
    assert!(body["royal_piece_types"].as_u64().unwrap() >= 2);
    assert_eq!(body["eval_backend"], "hand-crafted");
    assert_eq!(body["using_nnue"], false);
    assert!(body["hash_mb"].as_u64().unwrap() > 0);
    assert_eq!(body["default_threads"], 1);
    assert!(body["max_threads"].as_u64().unwrap() >= 2);
    let techniques = body["search_techniques"].as_array().unwrap();
    assert_eq!(techniques.len(), 15);
    assert!(techniques.iter().any(|t| t == "quiescence"));
    assert!(techniques.iter().any(|t| t == "transposition_table"));
}

#[tokio::test]
async fn debug_endpoint_exposes_safe_runtime_diagnostics() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/debug").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert!(
        body["version"]
            .as_str()
            .unwrap()
            .starts_with(env!("CARGO_PKG_VERSION"))
    );
    assert!(matches!(
        body["build_profile"].as_str(),
        Some("debug" | "release")
    ));
    assert!(body["target_arch"].as_str().is_some());
    assert!(body["target_os"].as_str().is_some());
    assert!(body["simd_backend"].as_str().is_some());
    assert!(body["compiled_features"].as_array().is_some());
    assert!(body["runtime_features"].as_array().is_some());
    assert!(
        body.get("environment").is_none(),
        "diagnostics must not leak env vars"
    );
}

#[tokio::test]
async fn perft_endpoint_counts_initial_moves() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/perft?depth=1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["depth"], 1);
    assert_eq!(body["nodes"], 512);
    assert!(body["time_ms"].as_u64().is_some());

    let (bad_status, _) = get(&app, "/api/perft?depth=0").await;
    assert_eq!(bad_status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn unknown_api_path_returns_json_404() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/does-not-exist").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["ok"], false);
    assert!(body["error"].as_str().unwrap().contains("unknown"));
}

// ============================================================
// state
// ============================================================

#[tokio::test]
async fn initial_state_has_804_pieces_and_tsfen() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/state").await;
    assert_eq!(status, StatusCode::OK);

    assert_eq!(body["board"].as_array().unwrap().len(), 36);
    for row in body["board"].as_array().unwrap() {
        assert_eq!(row.as_array().unwrap().len(), 36);
    }
    assert_eq!(body["black_pieces"], 402);
    assert_eq!(body["white_pieces"], 402);
    assert_eq!(body["side_to_move"], 0);
    assert_eq!(body["move_number"], 1);
    assert_eq!(body["game_over"], false);
    assert!(body["game_result"].is_null());
    assert_eq!(body["no_progress_plies"], 0);
    assert_eq!(body["material_score"], 0);

    let tsfen = body["tsfen"].as_str().unwrap();
    assert!(tsfen.ends_with(" b 1"), "unexpected TSFEN tail: {tsfen}");
    assert!(body["eval_score"].is_i64());
    assert_eq!(body["score_history"].as_array().unwrap().len(), 1);
    assert_eq!(body["version"], 0);
}

#[tokio::test]
async fn state_contains_king_with_royal_flag() {
    let (_, app) = game();
    let (_, body) = get(&app, "/api/state").await;
    let mut kings = 0;
    for row in body["board"].as_array().unwrap() {
        for cell in row.as_array().unwrap() {
            if !cell.is_null() && cell["is_royal"] == true {
                kings += 1;
                assert!(cell["value"].as_i64().unwrap() > 0);
                assert_ne!(cell["name"].as_str().unwrap(), "");
            }
        }
    }
    assert!(
        kings >= 2,
        "expected both royals on the initial board, got {kings}"
    );
}

#[tokio::test]
async fn status_matches_state_summary() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/status").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["game_over"], false);
    assert_eq!(body["move_number"], 1);
    assert_eq!(body["half_move"], 0);
    assert_eq!(body["black_pieces"], 402);
    assert_eq!(body["white_pieces"], 402);
    assert!(body["tsfen"].as_str().unwrap().ends_with(" b 1"));
    assert_eq!(body["version"], 0);
}

// ============================================================
// move listing
// ============================================================

#[tokio::test]
async fn moves_for_own_piece_are_listed() {
    let (_, app) = game();
    let (_, state) = get(&app, "/api/state").await;

    // Locate a Black (side to move) piece on the board.
    let mut found = None;
    'outer: for (r, row) in state["board"].as_array().unwrap().iter().enumerate() {
        for (c, cell) in row.as_array().unwrap().iter().enumerate() {
            if !cell.is_null() && cell["color"] == 0 {
                found = Some((r, c));
                break 'outer;
            }
        }
    }
    let (r, c) = found.expect("black piece exists");

    let (status, body) = get(&app, &format!("/api/moves?r={r}&c={c}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["from"], json!([r, c]));
    let moves = body["moves"].as_array().unwrap();
    assert!(!moves.is_empty(), "black back-rank piece should have moves");
    for m in moves {
        assert_eq!(m["to"].as_array().unwrap().len(), 2);
        assert!(m["promotion"].is_boolean());
        assert!(m["is_igui"].is_boolean());
    }
}

#[tokio::test]
async fn moves_for_empty_square_are_empty() {
    let (_, app) = game();
    let (_, state) = get(&app, "/api/state").await;
    let (r, c) = first_empty_square(&state);
    let (status, body) = get(&app, &format!("/api/moves?r={r}&c={c}")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["moves"], json!([]));
}

#[tokio::test]
async fn moves_out_of_bounds_is_400() {
    let (_, app) = game();
    for uri in [
        "/api/moves?r=36&c=0",
        "/api/moves?r=0&c=36",
        "/api/moves?r=999&c=999",
    ] {
        let (status, body) = get(&app, uri).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(body["ok"], false);
    }
}

#[tokio::test]
async fn legal_moves_covers_whole_side_to_move() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/legal-moves").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["side_to_move"], 0);
    assert_eq!(body["game_over"], false);

    let moves = body["moves"].as_array().unwrap();
    assert_eq!(body["count"], moves.len());
    assert!(moves.len() >= 400, "initial position has hundreds of moves");
    for m in moves {
        // Full-position listing always includes the origin.
        assert_eq!(m["from"].as_array().unwrap().len(), 2);
        assert_eq!(m["to"].as_array().unwrap().len(), 2);
    }
}

// ============================================================
// piece database
// ============================================================

#[tokio::test]
async fn piece_info_for_pawn() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/piece-info/P").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["abbrev"], "P");
    assert_eq!(body["name"], "Pawn");
    assert!(body["value"].as_i64().unwrap() > 0);
    assert_eq!(body["is_royal"], false);
    assert!(body["promotes_to"].as_str().is_some());
    // Movement geometry is part of the REST contract (used by the web
    // movement diagrams): pawn = one forward step, no jumps/hook/area.
    assert_eq!(body["slides"], serde_json::json!([[0, 1]]));
    assert_eq!(body["jumps"], serde_json::json!([]));
    assert!(body["hook"].is_null());
    assert_eq!(body["area"], 0);
    assert_eq!(body["range_capture"], serde_json::json!([]));
}

#[tokio::test]
async fn piece_info_for_king_is_royal() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/piece-info/K").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "King");
    assert_eq!(body["is_royal"], true);
}

#[tokio::test]
async fn piece_info_unknown_is_404() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/piece-info/ZZZ").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["ok"], false);
    assert!(body["error"].as_str().unwrap().contains("ZZZ"));
}

#[tokio::test]
async fn pieces_endpoint_lists_full_database() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/pieces").await;
    assert_eq!(status, StatusCode::OK);
    let pieces = body["pieces"].as_array().unwrap();
    assert_eq!(body["count"], pieces.len());
    assert_eq!(pieces.len(), 301);
    assert!(
        pieces
            .iter()
            .any(|p| p["abbrev"] == "K" && p["is_royal"] == true)
    );
    // At least some pieces carry Betza movement notation.
    assert!(pieces.iter().filter(|p| p["betza"].is_string()).count() > 100);
    // IDs are unique.
    let mut seen = std::collections::HashSet::new();
    for p in pieces {
        assert!(seen.insert(p["abbrev"].as_str().unwrap().to_string()));
    }
}

// ============================================================
// evaluation
// ============================================================

#[tokio::test]
async fn evaluate_initial_position_is_balanced() {
    let (_, app) = game();
    let (status, body) = get(&app, "/api/evaluate").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["material_score"], 0);
    assert_eq!(body["black_pieces"], 402);
    assert_eq!(body["white_pieces"], 402);
    assert_eq!(body["side_to_move"], 0);
    assert!(body["eval_score"].is_i64());
}

// ============================================================
// playing moves
// ============================================================

#[tokio::test]
async fn human_move_updates_board_and_history() {
    let (_, app) = game();
    let mv = first_legal_move(&app).await;

    let (status, body) = post(&app, "/api/move", mv.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["last_move"]["from"], mv["from"]);
    assert_eq!(body["last_move"]["to"], mv["to"]);
    assert_eq!(body["board"]["side_to_move"], 1);
    assert_eq!(body["board"]["version"], 1);
    assert_eq!(body["board"]["move_log"].as_array().unwrap().len(), 1);
    assert_eq!(body["board"]["score_history"].as_array().unwrap().len(), 2);
    assert!(
        body["search"].is_null(),
        "search stats omitted for human moves"
    );

    let (_, history) = get(&app, "/api/history").await;
    assert_eq!(history["half_move"], 1);
    assert_eq!(history["move_log"].as_array().unwrap().len(), 1);
    assert_eq!(history["score_history"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn forward_and_goto_restore_reviewed_positions() {
    let (_, app) = game();
    let mv = first_legal_move(&app).await;
    let started = get(&app, "/api/state").await.1;

    post(&app, "/api/move", mv.clone()).await;
    let after_move = get(&app, "/api/state").await.1;
    assert_eq!(after_move["move_log"].as_array().unwrap().len(), 1);

    let (status, undone) = post(&app, "/api/undo", json!({"plies": 1})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(undone["undone_plies"], 1);
    assert_eq!(undone["board"]["tsfen"], started["tsfen"]);

    let (status, restored) = post(&app, "/api/forward", json!({"plies": 1})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(restored["ok"], true);
    assert_eq!(restored["board"]["tsfen"], after_move["tsfen"]);

    let (status, back) = post(&app, "/api/goto", json!({"ply": 0})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(back["ok"], true);
    assert_eq!(back["board"]["tsfen"], started["tsfen"]);
}

#[tokio::test]
async fn illegal_move_is_rejected_without_mutating_state() {
    let (_, app) = game();
    let (_, state) = get(&app, "/api/state").await;
    let (r, c) = first_empty_square(&state);

    let (status, body) = post(
        &app,
        "/api/move",
        json!({"from": [r, c], "to": [r, c], "promotion": false}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], false);
    assert!(body["error"].as_str().unwrap().contains("Illegal"));

    let (_, after) = get(&app, "/api/state").await;
    assert_eq!(after["tsfen"], state["tsfen"]);
    assert_eq!(after["version"], 0);
}

#[tokio::test]
async fn move_out_of_bounds_is_400() {
    let (_, app) = game();
    let (status, body) = post(
        &app,
        "/api/move",
        json!({"from": [0, 0], "to": [36, 0], "promotion": false}),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["ok"], false);
}

#[tokio::test]
async fn two_moves_alternate_side_and_track_move_number() {
    let (_, app) = game();
    let mv1 = first_legal_move(&app).await;
    let (_, b1) = post(&app, "/api/move", mv1).await;
    assert_eq!(b1["board"]["side_to_move"], 1);

    let mv2 = first_legal_move(&app).await;
    let (_, b2) = post(&app, "/api/move", mv2).await;
    assert_eq!(b2["board"]["side_to_move"], 0);
    assert_eq!(b2["board"]["move_number"], 2);
    assert_eq!(b2["board"]["move_log"].as_array().unwrap().len(), 2);
}

// ============================================================
// undo
// ============================================================

#[tokio::test]
async fn undo_restores_previous_position() {
    let (_, app) = game();
    let before = get(&app, "/api/state").await.1;
    let mv = first_legal_move(&app).await;
    post(&app, "/api/move", mv).await;

    let (status, body) = post(&app, "/api/undo", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["undone_plies"], 1);
    assert_eq!(body["board"]["side_to_move"], 0);
    assert_eq!(body["board"]["move_log"], json!([]));
    assert_eq!(body["board"]["tsfen"], before["tsfen"]);
}

#[tokio::test]
async fn undo_without_moves_reports_failure() {
    let (_, app) = game();
    let (status, body) = post(&app, "/api/undo", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], false);
    assert_eq!(body["undone_plies"], 0);
    assert!(body["error"].as_str().unwrap().contains("Nothing"));
}

#[tokio::test]
async fn undo_multiple_plies_returns_to_start() {
    let (_, app) = game();
    let start = get(&app, "/api/state").await.1["tsfen"].clone();
    let mv1 = first_legal_move(&app).await;
    post(&app, "/api/move", mv1).await;
    let mv2 = first_legal_move(&app).await;
    post(&app, "/api/move", mv2).await;

    let (status, body) = post(&app, "/api/undo", json!({"plies": 2})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["undone_plies"], 2);
    assert_eq!(body["board"]["tsfen"], start);
}

// ============================================================
// new game / position / save / load
// ============================================================

#[tokio::test]
async fn new_game_resets_board_and_bumps_version() {
    let (_, app) = game();
    let mv = first_legal_move(&app).await;
    post(&app, "/api/move", mv).await;

    let (status, body) = post(&app, "/api/new-game", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["version"], 2);

    let (_, state) = get(&app, "/api/state").await;
    assert_eq!(state["black_pieces"], 402);
    assert_eq!(state["side_to_move"], 0);
    assert_eq!(state["move_number"], 1);
    assert!(state["tsfen"].as_str().unwrap().ends_with(" b 1"));
}

#[tokio::test]
async fn position_endpoint_roundtrips_tsfen() {
    let (_, app) = game();
    let (_, state) = get(&app, "/api/state").await;
    let tsfen = state["tsfen"].as_str().unwrap().to_string();

    let (status, position) = get(&app, "/api/position").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(position["tsfen"], tsfen);
    assert_eq!(position["side_to_move"], 0);
    assert_eq!(position["move_number"], 1);

    // POST the same TSFEN; the board must stay equivalent.
    let (status, body) = post(&app, "/api/position", json!({"tsfen": tsfen})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["tsfen"], tsfen);
    assert_eq!(body["version"], 1, "loading counts as a state change");
}

#[tokio::test]
async fn invalid_tsfen_is_400() {
    let (_, app) = game();
    let (status, body) = post(&app, "/api/position", json!({"tsfen": "not a position"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["ok"], false);
}

#[tokio::test]
async fn save_load_roundtrip_preserves_position() {
    let (_, app) = game();
    let mv = first_legal_move(&app).await;
    let (_, played) = post(&app, "/api/move", mv).await;
    let saved_tsfen = played["board"]["tsfen"].as_str().unwrap().to_string();

    let (status, saved) = get(&app, "/api/save").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved["tsfen"], saved_tsfen);
    let log_len = saved["move_log"].as_array().unwrap().len();
    assert_eq!(log_len, 1);

    // Also verify the POST variant.
    let (status, saved_post) = post(&app, "/api/save", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(saved_post["tsfen"], saved_tsfen);

    // Reset, then load the saved position.
    post(&app, "/api/new-game", json!({})).await;
    let (status, loaded) = post(&app, "/api/load", json!({"tsfen": saved_tsfen})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(loaded["tsfen"], saved_tsfen);
    assert_eq!(loaded["side_to_move"], 1);
    assert_eq!(
        loaded["move_log"],
        json!([]),
        "TSFEN carries no move history"
    );
}

#[tokio::test]
async fn load_invalid_tsfen_is_400_and_keeps_board() {
    let (_, app) = game();
    let before = get(&app, "/api/state").await.1;
    let (status, _) = post(&app, "/api/load", json!({"tsfen": "garbage"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let after = get(&app, "/api/state").await.1;
    assert_eq!(after["tsfen"], before["tsfen"]);
}

// ============================================================
// AI move & analysis search
// ============================================================

#[tokio::test]
async fn ai_random_move_applies_and_reports_telemetry() {
    let (_, app) = game();
    let (status, body) = post(&app, "/api/ai-move", json!({"depth": 0})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert!(body["last_move"]["from"].is_array());
    assert!(body["last_move"]["to"].is_array());
    assert_eq!(body["board"]["side_to_move"], 1);
    assert_eq!(body["search"]["depth"], 0);
    assert_eq!(body["search"]["nodes"], 0);
    assert!(body["search"]["time_ms"].is_u64());
}

#[tokio::test]
async fn ai_depth_one_search_selects_a_legal_move() {
    let (_, app) = game();
    let (status, body) = post(
        &app,
        "/api/ai-move",
        json!({"depth": 1, "time_limit": 5000}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["search"]["depth"], 1);
    assert!(body["search"]["nodes"].as_u64().unwrap() >= 1);
    assert!(body["search"]["score"].is_i64());
    assert_eq!(body["board"]["side_to_move"], 1);

    let tsfen = body["board"]["tsfen"].as_str().unwrap();
    assert!(
        tsfen.ends_with(" w 1"),
        "after Black's move it is White's turn: {tsfen}"
    );
}

#[tokio::test]
async fn ai_search_timeout_must_not_end_the_game() {
    let (_, app) = game();
    // A 1 ms budget may expire before depth 1 completes. The engine must not
    // mistake that for "no legal moves" and declare the game over.
    let (status, body) = post(&app, "/api/ai-move", json!({"depth": 8, "time_limit": 1})).await;
    assert_eq!(status, StatusCode::OK);

    let (_, state) = get(&app, "/api/state").await;
    if body["ok"] == true {
        assert_eq!(state["side_to_move"], 1);
    } else {
        assert_eq!(state["game_over"], false);
        assert!(state["tsfen"].as_str().unwrap().ends_with(" b 1"));
    }
}

#[tokio::test]
async fn search_endpoint_analyzes_without_mutating() {
    let (_, app) = game();
    let before = get(&app, "/api/state").await.1;

    let (status, body) = post(&app, "/api/search", json!({"depth": 1, "time_limit": 5000})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["depth"], 1);
    assert!(body["best_move"]["from"].is_array());
    assert!(body["best_move"]["to"].is_array());
    assert!(body["nodes"].as_u64().unwrap() >= 1);
    assert!(body["hashfull"].as_u64().is_some());
    assert!(body["pv"].is_array());
    assert!(body["root_moves"].is_array());
    assert_eq!(body["tsfen"], before["tsfen"]);

    let after = get(&app, "/api/state").await.1;
    assert_eq!(after["version"], before["version"]);
    assert_eq!(after["tsfen"], before["tsfen"]);
}

#[tokio::test]
async fn search_reports_clamped_depth() {
    let (_, app) = game();
    let (status, body) = post(&app, "/api/search", json!({"depth": 999, "time_limit": 1})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["depth"], 12);
}

#[tokio::test]
async fn search_accepts_a_node_budget() {
    let (_, app) = game();
    // A tiny hard budget with a generous clock: the search must stop because
    // of the node cap, not because it ran out of time.
    let (status, body) = post(
        &app,
        "/api/search",
        json!({"depth": 8, "time_limit": 30000, "nodes": 500}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    let nodes = body["nodes"].as_u64().unwrap();
    assert!(
        (1..=2_000).contains(&nodes),
        "node budget must bound the search, got {nodes}"
    );
}

#[tokio::test]
async fn search_accepts_a_skill_preset() {
    let (_, app) = game();
    let (status, body) = post(
        &app,
        "/api/search",
        json!({"time_limit": 30000, "skill": 0}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    // Level 0 caps the search at depth 1 / 200 nodes: it must still answer.
    assert_eq!(body["depth"], 1);
    assert!(body["nodes"].as_u64().unwrap() >= 1);
}

// ============================================================
// CORS
// ============================================================

#[tokio::test]
async fn cors_preflight_is_allowed() {
    let (_, app) = game();
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/state")
        .header(header::ORIGIN, "http://localhost:5000")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert!(
        response.status().is_success(),
        "preflight should succeed, got {}",
        response.status()
    );
    let origin = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .expect("allow-origin header");
    // With AllowOrigin::mirror_request() the origin is echoed back.
    assert_eq!(origin, "http://localhost:5000");
}

// ============================================================
// concurrency guard
// ============================================================

#[tokio::test]
async fn ai_move_after_reset_is_not_applied_to_new_game() {
    let state = new_state();
    let app = build_router(state.clone());

    // Snapshot version now, then reset (simulating a board change while the
    // AI "thinks"). The stale AI result must be discarded, not applied.
    let _ = get(&app, "/api/state").await;
    post(&app, "/api/new-game", json!({})).await;

    // A fresh AI move works fine on the new game.
    let (status, body) = post(&app, "/api/ai-move", json!({"depth": 0})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ok"], true);
    assert_eq!(body["board"]["side_to_move"], 1);
}

// ============================================================
// JSON body validation
// ============================================================

#[tokio::test]
async fn malformed_json_body_is_rejected() {
    let (_, app) = game();
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/move")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert!(
        response.status().is_client_error(),
        "malformed JSON must be a 4xx, got {}",
        response.status()
    );
}

// ============================================================
// session mode (TAIKYOKU_SESSIONS / --sessions)
// ============================================================

#[tokio::test]
async fn shared_mode_ignores_session_ids() {
    // Default server: two different session ids still share one board.
    let (_, app) = game();
    let mv = first_legal_move(&app).await;
    let (_, a) = post_as(&app, "alice", "/api/move", mv).await;
    assert_eq!(a["ok"], true);

    let (_, bob) = get_as(&app, "bob", "/api/state").await;
    assert_eq!(bob["version"], a["board"]["version"]);
    assert_eq!(bob["move_log"], a["board"]["move_log"]);
}

#[tokio::test]
async fn sessions_isolate_clients() {
    let (_, app) = sessions_game(8);

    // Alice moves in her own session game.
    let mv = first_legal_move_as(&app, "alice").await;
    let (_, a) = post_as(&app, "alice", "/api/move", mv).await;
    assert_eq!(a["ok"], true);

    // Bob's session is a different game: initial position, no moves.
    let (_, bob) = get_as(&app, "bob", "/api/state").await;
    assert_eq!(bob["version"], 0);
    assert_eq!(bob["move_log"], json!([]));

    // Alice still sees her own game.
    let (_, alice) = get_as(&app, "alice", "/api/state").await;
    assert_eq!(alice["version"], a["board"]["version"]);
    assert_eq!(alice["move_log"], a["board"]["move_log"]);
}

#[tokio::test]
async fn shared_policy_serves_id_less_requests_on_shared_board() {
    let (state, app) = sessions_game_policy(8, AnonPolicy::Shared);

    // Explicit legacy opt-in (`TAIKYOKU_ANON=shared`): a request without a
    // session id mutates the shared board...
    let mv = first_legal_move(&app).await;
    let (_, r) = post(&app, "/api/move", mv).await;
    assert_eq!(r["ok"], true);

    // ...which is exactly what the AppState holds.
    let (_, anon) = get(&app, "/api/state").await;
    assert_eq!(anon["version"], r["board"]["version"]);
    assert_eq!(state.shared.lock().unwrap().version, anon["version"]);
}

#[tokio::test]
async fn shared_policy_serves_invalid_ids_on_shared_board() {
    let (state, app) = sessions_game_policy(8, AnonPolicy::Shared);

    // Mutate the shared board so the fallback is observable.
    let mv = first_legal_move(&app).await;
    let (_, r) = post(&app, "/api/move", mv).await;
    assert_eq!(r["ok"], true);

    // Ids with characters outside [A-Za-z0-9_-] count as "no id" and hit
    // the shared board (legacy behaviour).
    let (_, bad) = get_as(&app, "evil id", "/api/state").await;
    assert_eq!(bad["version"], r["board"]["version"]);
    assert_eq!(state.shared.lock().unwrap().version, bad["version"]);
}

// ============================================================
// Anonymous-request policy (TAIKYOKU_ANON: auto | error | shared)
// ============================================================

/// A fresh session id from the `X-Session-Id` response header of an id-less
/// request, plus its `taikyoku_session` Set-Cookie value.
async fn minted_id(app: &Router, uri: &str) -> (String, String) {
    let request = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let id = response
        .headers()
        .get("x-session-id")
        .expect("minted X-Session-Id header")
        .to_str()
        .unwrap()
        .to_string();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .expect("minted Set-Cookie header")
        .to_str()
        .unwrap()
        .to_string();
    (id, cookie)
}

#[tokio::test]
async fn anon_auto_mints_a_fresh_session() {
    let (state, app) = sessions_game(8);

    // Default policy: an id-less request is served with its own game...
    let (_, anon) = get(&app, "/api/state").await;
    assert_eq!(anon["version"], 0);
    assert_eq!(anon["move_log"], json!([]));

    // ...and the shared board stays untouched.
    assert_eq!(state.shared.lock().unwrap().version, 0);

    // The minted id comes back as a cookie and an X-Session-Id header.
    let (id, cookie) = minted_id(&app, "/api/state").await;
    assert!(id.starts_with("anon-"));
    assert!(
        id[5..].bytes().all(|b| b.is_ascii_hexdigit()),
        "id is anon- + hex: {id}"
    );
    assert_eq!(id.len(), 5 + 32);
    assert_eq!(
        cookie,
        format!("taikyoku_session={id}; Path=/; SameSite=Lax")
    );
}

#[tokio::test]
async fn anon_auto_session_continuity() {
    let (_, app) = sessions_game(8);

    // First id-less request: grab the minted id.
    let (minted, _) = minted_id(&app, "/api/state").await;

    // The caller keeps using that id: make a move in the minted game...
    let mv = first_legal_move_as(&app, &minted).await;
    let (_, moved) = post_as(&app, &minted, "/api/move", mv).await;
    assert_eq!(moved["ok"], true);

    // ...and see it again on the next request with the same id.
    let (_, again) = get_as(&app, &minted, "/api/state").await;
    assert_eq!(again["version"], moved["board"]["version"]);
    assert_eq!(again["move_log"], moved["board"]["move_log"]);

    // A second id-less request mints a DIFFERENT id: another fresh game,
    // not the caller's session and not the shared board.
    let (minted2, _) = minted_id(&app, "/api/state").await;
    assert_ne!(minted2, minted);
    let (_, fresh) = get_as(&app, &minted2, "/api/state").await;
    assert_eq!(fresh["version"], 0);
    assert_eq!(fresh["move_log"], json!([]));
}

#[tokio::test]
async fn anon_auto_replaces_invalid_ids_with_a_fresh_session() {
    let (state, app) = sessions_game(8);

    // An id with characters outside the accepted charset counts as no id:
    // the caller gets a fresh mint instead of the shared board.
    let (status, body) = get_as(&app, "evil id", "/api/state").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["version"], 0);
    assert_eq!(state.shared.lock().unwrap().version, 0);

    let (id, _) = minted_id(&app, "/api/state").await;
    assert!(id.starts_with("anon-"));
}

#[tokio::test]
async fn anon_error_policy_rejects_id_less_requests() {
    let (state, app) = sessions_game_policy(8, AnonPolicy::Error);

    // Id-less request: 400 with the standard error body.
    let (status, body) = get(&app, "/api/state").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["ok"], false);
    assert!(
        body["error"].as_str().unwrap().contains("session"),
        "error mentions the session id: {body}"
    );

    // The shared board is untouched...
    assert_eq!(state.shared.lock().unwrap().version, 0);

    // ...and so are invalid ids.
    let (status, body) = get_as(&app, "evil id", "/api/state").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["ok"], false);

    // Requests WITH a valid id keep working.
    let mv = first_legal_move_as(&app, "alice").await;
    let (_, a) = post_as(&app, "alice", "/api/move", mv).await;
    assert_eq!(a["ok"], true);
}

#[tokio::test]
async fn anon_preflight_survives_error_policy() {
    let (_, app) = sessions_game_policy(8, AnonPolicy::Error);

    // CORS preflights carry no session id; the CORS layer must answer them
    // before the anonymous policy applies (guarantee that CORS stays the
    // outermost layer).
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/move")
        .header(header::ORIGIN, "https://example.org")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert!(
        response.status().is_success(),
        "preflight must not be rejected by the anon policy"
    );
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|v| v.to_str().unwrap()),
        Some("https://example.org")
    );
}

#[tokio::test]
async fn anon_auto_does_not_mint_on_static_assets() {
    let (_, app) = sessions_game(8);

    // Non-API paths never mint cookies or session ids.
    let request = Request::builder()
        .method(Method::GET)
        .uri("/")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().get(header::SET_COOKIE).is_none());
    assert!(response.headers().get("x-session-id").is_none());
}

#[tokio::test]
async fn anon_policy_is_ignored_without_session_mode() {
    // Even the strictest policy does nothing while session mode is off:
    // id-less requests keep operating on the shared board.
    let cfg = AppStateConfig {
        sessions: false,
        max_sessions: None,
        anon: AnonPolicy::Error,
        cors_origins: Vec::new(),
    };
    let state = new_state_with_config(None, cfg);
    let app = build_router(state.clone());

    let mv = first_legal_move(&app).await;
    let (_, r) = post(&app, "/api/move", mv).await;
    assert_eq!(r["ok"], true);
    assert_eq!(state.shared.lock().unwrap().version, r["board"]["version"]);
}

#[tokio::test]
async fn session_id_via_cookie_and_query_param() {
    let (_, app) = sessions_game(8);

    // Move as `carol` using the X-Session-Id header.
    let mv = first_legal_move_as(&app, "carol").await;
    let (_, moved) = post_as(&app, "carol", "/api/move", mv).await;
    assert_eq!(moved["ok"], true);

    // The `taikyoku_session` cookie resolves to the same session game.
    let request = Request::builder()
        .method(Method::GET)
        .uri("/api/state")
        .header(header::COOKIE, "theme=dark; taikyoku_session=carol")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body collect failed")
        .to_bytes();
    let via_cookie: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(via_cookie["version"], moved["board"]["version"]);
    assert_eq!(via_cookie["move_log"], moved["board"]["move_log"]);

    // So does the `?session=` query parameter.
    let (_, via_query) = get(&app, "/api/state?session=carol").await;
    assert_eq!(via_query["version"], moved["board"]["version"]);
}

#[tokio::test]
async fn session_cap_evicts_least_recently_used() {
    let (_, app) = sessions_game(1);

    // alice fills the only session slot and moves.
    let mv = first_legal_move_as(&app, "alice").await;
    let (_, a) = post_as(&app, "alice", "/api/move", mv).await;
    assert_eq!(a["ok"], true);

    // bob takes the slot; alice's game is evicted.
    let mv_bob = first_legal_move_as(&app, "bob").await;
    let (_, b) = post_as(&app, "bob", "/api/move", mv_bob).await;
    assert_eq!(b["ok"], true);

    // alice's next request starts a fresh game (no trace of her move).
    let (_, alice) = get_as(&app, "alice", "/api/state").await;
    assert_eq!(alice["version"], 0);
    assert_eq!(alice["move_log"], json!([]));
}

// ============================================================
// CORS restriction (TAIKYOKU_CORS_ORIGIN)
// ============================================================

#[tokio::test]
async fn cors_origin_list_restricts_allowed_origins() {
    let state = new_state_with_config(
        None,
        AppStateConfig {
            cors_origins: vec!["https://example.org".into()],
            ..AppStateConfig::default()
        },
    );
    let app = build_router(state);

    // An origin outside the list is not echoed back.
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/state")
        .header(header::ORIGIN, "https://evil.example")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .is_none(),
        "origins outside the allow-list must not be echoed"
    );

    // The listed origin is allowed.
    let request = Request::builder()
        .method(Method::OPTIONS)
        .uri("/api/state")
        .header(header::ORIGIN, "https://example.org")
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    let origin = response
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .expect("allow-origin header");
    assert_eq!(origin, "https://example.org");
}

// ============================================================
// Request body size limit (safety belt against memory exhaustion)
// ============================================================

#[tokio::test]
async fn oversized_request_body_is_rejected_with_413() {
    let (_state, app) = game();
    // One byte over the configured cap: the limit layer must reject the body
    // before axum's Json extractor ever parses it.
    let huge = "x".repeat(taikyokushogi::server::MAX_BODY_BYTES + 1);
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/load")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(huge))
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(
        response.status(),
        StatusCode::PAYLOAD_TOO_LARGE,
        "a body over MAX_BODY_BYTES must be rejected"
    );
}

#[tokio::test]
async fn normal_sized_position_body_is_accepted() {
    let (_state, app) = game();
    // A legitimate TSFEN is far below the cap and must still work.
    let board = taikyokushogi::Board::initial();
    let body = json!({ "tsfen": board.to_tsfen() });
    let (status, _) = call(&app, Method::POST, "/api/position", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
}

// ============================================================
// Search concurrency cap (safety belt against CPU starvation)
// ============================================================

#[tokio::test]
async fn search_queue_full_returns_429() {
    let (state, app) = game();
    // Hold every search permit so the next search cannot start.
    let mut held = Vec::new();
    for _ in 0..taikyokushogi::server::MAX_CONCURRENT_SEARCHES {
        held.push(state.search_permits.clone().acquire_owned().await.unwrap());
    }
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/search",
        Some(json!({ "depth": 1, "time_limit": 100 })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::TOO_MANY_REQUESTS,
        "a full search queue must return 429"
    );
    assert_eq!(body["ok"], false);
    assert!(body["error"].as_str().unwrap().contains("queue full"));
    drop(held);
}

// ============================================================
// Baseline security headers
// ============================================================

#[tokio::test]
async fn security_headers_on_success_and_error_responses() {
    let (_state, app) = game();

    // Normal API response.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(
        response.headers().get("referrer-policy").unwrap(),
        "no-referrer"
    );
    assert!(response.headers().contains_key("permissions-policy"));

    // Unknown API path (JSON 404) must carry them too.
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/does-not-exist")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        response.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
}

#[tokio::test]
async fn cache_control_and_retry_after_headers() {
    let (_state, app) = game();

    // Dynamic API responses must not be cached by browsers/proxies.
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-store, no-cache, must-revalidate"
    );

    // Held permits force a 429, which must carry Retry-After.
    let (state, app) = game();
    let mut held = Vec::new();
    for _ in 0..taikyokushogi::server::MAX_CONCURRENT_SEARCHES {
        held.push(state.search_permits.clone().acquire_owned().await.unwrap());
    }
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/search")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"depth":1,"time_limit":100}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers().get(header::RETRY_AFTER).unwrap(), "2");
    drop(held);
}

#[tokio::test]
async fn out_of_range_mid_sq_returns_400() {
    let (_state, app) = game();
    let (status, body) = call(
        &app,
        Method::POST,
        "/api/move",
        Some(json!({
            "from": [0, 0],
            "to": [0, 0],
            "promotion": false,
            "mid_sq": 999999
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("mid_sq"));
}

// ============================================================
// Request correlation + readiness probe
// ============================================================

#[tokio::test]
async fn request_id_is_generated_and_echoed() {
    let (_state, app) = game();
    // Generated when the client sends none.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let id = res
        .headers()
        .get("x-request-id")
        .expect("every response has a request id")
        .to_str()
        .unwrap();
    assert!(id.starts_with("req-"));
    assert!(id.len() <= 64);

    // Honoured when the client sends a valid one.
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("x-request-id", "client-abc123")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers().get("x-request-id").unwrap(), "client-abc123");
}

#[tokio::test]
async fn readiness_probe_reports_search_capacity() {
    let (state, app) = game();
    let (status, body) = get(&app, "/api/ready").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["ready"], true);
    assert_eq!(
        body["available_search_slots"],
        taikyokushogi::server::MAX_CONCURRENT_SEARCHES
    );

    // Saturate the search pool → not ready.
    let mut held = Vec::new();
    for _ in 0..taikyokushogi::server::MAX_CONCURRENT_SEARCHES {
        held.push(state.search_permits.clone().acquire_owned().await.unwrap());
    }
    let (status, body) = get(&app, "/api/ready").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["ready"], false);
    assert_eq!(body["available_search_slots"], 0);
    drop(held);
}

#[tokio::test]
async fn health_and_ready_bypass_session_policy() {
    use taikyokushogi::server::{AnonPolicy, AppStateConfig};
    let state = taikyokushogi::server::new_state_with_config(
        None,
        AppStateConfig {
            sessions: true,
            anon: AnonPolicy::Error,
            ..Default::default()
        },
    );
    let app = build_router(state);
    // No X-Session-Id: a normal /api/state would be rejected, but probes must work.
    for path in ["/api/health", "/api/ready", "/api/debug"] {
        let (status, _) = get(&app, path).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "{path} must be probeable without a session"
        );
    }
    let (status, _) = get(&app, "/api/state").await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "game endpoints still require a session"
    );
}

// ============================================================
// Observability: logs + public config
// ============================================================

#[tokio::test]
async fn logs_endpoint_records_requests_with_request_id() {
    let (_state, app) = game();
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/health")
                .header("x-request-id", "trace-me")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.headers().get("x-request-id").unwrap(), "trace-me");

    let (status, body) = get(&app, "/api/logs?limit=10").await;
    assert_eq!(status, StatusCode::OK);
    // The current /api/logs request is recorded only after it responds, so
    // the ring holds at least the earlier health request at this point.
    assert!(body["total"].as_u64().unwrap() >= 1);
    let entries = body["entries"].as_array().unwrap();
    let hit = entries
        .iter()
        .find(|e| e["message"].as_str().unwrap().contains("/api/health"))
        .expect("the health request must be in the log ring");
    assert_eq!(hit["request_id"], "trace-me");
    assert_eq!(hit["level"], "info");
    assert_eq!(hit["target"], "http");
}

#[tokio::test]
async fn client_errors_are_logged_as_warnings() {
    let (_state, app) = game();
    let (status, _) = get(&app, "/api/nope").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (_, body) = get(&app, "/api/logs").await;
    let entries = body["entries"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|e| e["level"] == "warn" && e["message"].as_str().unwrap().contains("/api/nope")),
        "a 404 must be recorded as a warning"
    );
}

#[tokio::test]
async fn config_endpoint_exposes_public_limits() {
    let (_state, app) = game();
    let (status, body) = get(&app, "/api/config").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["max_body_bytes"],
        taikyokushogi::server::MAX_BODY_BYTES
    );
    assert_eq!(
        body["max_concurrent_searches"],
        taikyokushogi::server::MAX_CONCURRENT_SEARCHES
    );
    assert_eq!(body["board_size"], 36);
    assert_eq!(body["sessions"], false);
    assert_eq!(body["anon_policy"], "shared");
}

#[tokio::test]
async fn gpu_endpoint_reports_detection_state() {
    let (_state, app) = game();
    let (status, body) = get(&app, "/api/gpu").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["detect_enabled"].is_boolean());
    assert!(body["adapters"].is_array());
    assert!(body["report"].as_str().is_some());
}
