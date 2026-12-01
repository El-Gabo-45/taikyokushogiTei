//! Generate `web/src/data/pieces.json` from the engine's immutable piece
//! database so the WASM backend can serve exactly the same metadata as
//! `GET /api/pieces`:
//!
//! ```sh
//! cargo run --quiet --example dump_pieces > web/src/data/pieces.json
//! ```

use serde::Serialize;

#[derive(Serialize)]
#[allow(clippy::struct_excessive_bools)]
struct Piece {
    abbrev: &'static str,
    name: &'static str,
    value: i32,
    promotes_to: Option<&'static str>,
    slide_directions: usize,
    jump_destinations: usize,
    has_hook: bool,
    area_steps: u8,
    has_range_capture: bool,
    has_igui: bool,
    is_royal: bool,
    betza: Option<&'static str>,
    slides: Vec<taikyokushogi::SlideRay>,
    jumps: Vec<taikyokushogi::JumpDelta>,
    hook: Option<&'static str>,
    area: u8,
    range_capture: Vec<u8>,
}

#[allow(clippy::expect_used)]
fn main() {
    let pieces: Vec<Piece> = taikyokushogi::all_pieces()
        .into_iter()
        .map(|p| Piece {
            abbrev: p.abbrev,
            name: p.name,
            value: p.value,
            promotes_to: p.promotes_to,
            slide_directions: p.slide_directions,
            jump_destinations: p.jump_destinations,
            has_hook: p.flags.has_hook(),
            area_steps: p.area_steps,
            has_range_capture: p.flags.has_range_capture(),
            has_igui: p.flags.has_igui(),
            is_royal: p.flags.is_royal(),
            betza: p.betza,
            slides: p.slides.clone(),
            jumps: p.jumps.clone(),
            hook: p.hook,
            area: p.area,
            range_capture: p.range_capture.clone(),
        })
        .collect();
    let payload = serde_json::json!({ "count": pieces.len(), "pieces": pieces });
    println!(
        "{}",
        serde_json::to_string_pretty(&payload).expect("serialization failed")
    );
}
