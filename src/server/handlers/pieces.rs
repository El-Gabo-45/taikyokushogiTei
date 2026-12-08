use axum::Json;
use axum::extract::Path;
use std::sync::OnceLock;

use super::ApiError;
use crate::server::types::{PieceInfoResponse, PieceListResponse};
pub(super) fn piece_response(p: &crate::PieceInfo) -> PieceInfoResponse {
    PieceInfoResponse {
        abbrev: p.abbrev.to_string(),
        name: p.name.to_string(),
        value: p.value,
        promotes_to: p.promotes_to.map(std::string::ToString::to_string),
        slide_directions: p.slide_directions,
        jump_destinations: p.jump_destinations,
        movement_flags: crate::server::types::PieceInfoMovementFlags {
            has_hook: p.flags.has_hook(),
            has_range_capture: p.flags.has_range_capture(),
        },
        area_steps: p.area_steps,
        status_flags: crate::server::types::PieceInfoStatusFlags {
            has_igui: p.flags.has_igui(),
            is_royal: p.flags.is_royal(),
        },
        betza: p.betza.map(std::string::ToString::to_string),
        slides: p.slides.clone(),
        jumps: p.jumps.clone(),
        hook: p.hook.map(std::string::ToString::to_string),
        area: p.area,
        range_capture: p.range_capture.clone(),
    }
}

/// The piece database is immutable for the life of the process. Building the
/// response clones ~1000 strings, so cache it once instead of doing that work
/// on every UI load/refresh.
static PIECES_CACHE: OnceLock<PieceListResponse> = OnceLock::new();

pub(super) fn piece_list() -> &'static PieceListResponse {
    PIECES_CACHE.get_or_init(|| {
        let all = crate::all_pieces();
        PieceListResponse {
            count: all.len(),
            pieces: all.iter().map(piece_response).collect(),
        }
    })
}

pub async fn get_pieces() -> Json<PieceListResponse> {
    Json(piece_list().clone())
}

/// # Errors
///
/// Returns an error for invalid input or conflicting game state.
pub async fn get_piece_info(
    Path(abbrev): Path<String>,
) -> Result<Json<PieceInfoResponse>, ApiError> {
    match crate::piece_info(&abbrev) {
        Some(info) => Ok(Json(piece_response(&info))),
        None => Err(ApiError::not_found(format!(
            "unknown piece abbrev: {abbrev}"
        ))),
    }
}
