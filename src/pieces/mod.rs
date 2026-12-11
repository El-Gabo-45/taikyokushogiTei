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

/// Piece definitions: 301 piece types, Betza parser, movements, promotions, setup.
use crate::types::{E, Movement, N, NE, NW, RANK_NORMAL, RANK_ROYAL, S, SE, SW, W};
use std::collections::HashMap;
use std::sync::OnceLock;

/// A (row, col) jump/step delta.
pub(super) type JumpDelta = (i8, i8);
/// A (direction, range) slide descriptor.
pub(super) type SlideDir = (u8, u8);

// ============================================================
// Piece type IDs (1-based, 0 = no piece)
// ============================================================
// Generated from PIECE_DEFS order below. ID = index + 1.

mod defs;
use defs::PIECE_DEFS;

// Compile-time copies of the per-piece material value and rank.
//
// `value` and `rank` are read for every captured square in `apply_move` /
// `undo_move` and for every target square of a range-capture sweep. Resolving
// the definition slice with a bounds check and a stride multiply was a visible
// slice of the range-capture profile; a flat 512-entry table turns each query
// into one indexed load from read-only data. Building them with `const fn`
// (like the promotion-zone tables) avoids a runtime `OnceLock` check too.
const fn build_value_table() -> [i32; 512] {
    let mut table = [0i32; 512];
    let mut i = 0usize;
    while i < PIECE_DEFS.len() && i < 511 {
        table[i + 1] = PIECE_DEFS[i].value;
        i += 1;
    }
    table
}

const fn build_rank_table() -> [u8; 512] {
    let mut table = [RANK_NORMAL; 512];
    let mut i = 0usize;
    while i < PIECE_DEFS.len() && i < 511 {
        table[i + 1] = PIECE_DEFS[i].rank;
        i += 1;
    }
    table
}

const fn build_can_promote_table() -> [bool; 512] {
    let mut table = [false; 512];
    let mut i = 0usize;
    while i < PIECE_DEFS.len() && i < 511 {
        table[i + 1] = PIECE_DEFS[i].promotes_to.is_some();
        i += 1;
    }
    table
}

static VALUE_TABLE: [i32; 512] = build_value_table();
static RANK_TABLE: [u8; 512] = build_rank_table();
static CAN_PROMOTE_TABLE: [bool; 512] = build_can_promote_table();

// ============================================================
// Piece data store (initialized once)
// ============================================================
pub struct PieceStore {
    pub count: usize,
    abbrev_to_id: HashMap<String, u16>,
    movements: Vec<Movement>,
    promotes_to: Vec<u16>, // 0 = no promotion
}

static STORE: OnceLock<PieceStore> = OnceLock::new();

pub fn store() -> &'static PieceStore {
    STORE.get_or_init(init_store)
}

/// Direct-indexed copy of [`PieceStore::promotes_to`] (0 = no promotion).
///
/// [`promotes_to`] is on the move-generation hot path: every generated move
/// asks whether its piece can promote, so resolving the `OnceLock`-guarded
/// store and bounds-checking a `Vec` per move showed up in profiles. A fixed
/// 512-entry table turns that into one indexed load.
type PromotesToTable = Box<[u16; 512]>;
static PROMOTES_TO: OnceLock<PromotesToTable> = OnceLock::new();

fn promotes_to_table() -> &'static [u16; 512] {
    PROMOTES_TO.get_or_init(|| {
        let s = store();
        let mut table = Box::new([0u16; 512]);
        for pt in 1..=s.count.min(511) {
            table[pt] = s.promotes_to[pt];
        }
        table
    })
}

/// `MUST_PROMOTE_FAR[pt]` is true when the piece must promote on the farthest
/// rank. Precomputed because [`must_promote_at_far_rank`] is called for every
/// generated promotion-zone move.
type MustPromoteFarTable = Box<[bool; 512]>;
static MUST_PROMOTE_FAR: OnceLock<MustPromoteFarTable> = OnceLock::new();

fn must_promote_far_table() -> &'static [bool; 512] {
    MUST_PROMOTE_FAR.get_or_init(|| {
        let mut table = Box::new([false; 512]);
        for ab in FORCED_PROMO_ABBREVS {
            if let Some(pt) = find_by_abbrev(ab)
                && (pt as usize) < 512
            {
                table[pt as usize] = true;
            }
        }
        table
    })
}

pub fn abbrev(pt: u16) -> &'static str {
    if pt == 0 || pt as usize > PIECE_DEFS.len() {
        return "";
    }
    PIECE_DEFS[pt as usize - 1].abbrev
}

pub fn name(pt: u16) -> &'static str {
    if pt == 0 || pt as usize > PIECE_DEFS.len() {
        return "";
    }
    PIECE_DEFS[pt as usize - 1].name
}

pub fn value(pt: u16) -> i32 {
    VALUE_TABLE[(pt as usize).min(511)]
}

pub fn rank(pt: u16) -> u8 {
    RANK_TABLE[(pt as usize).min(511)]
}

pub fn is_royal(pt: u16) -> bool {
    rank(pt) == RANK_ROYAL
}

/// Betza movement notation for a piece type, when the database defines one.
pub fn betza(pt: u16) -> Option<&'static str> {
    if pt == 0 || pt as usize > PIECE_DEFS.len() {
        return None;
    }
    PIECE_DEFS[pt as usize - 1].betza
}

pub fn promotes_to(pt: u16) -> Option<u16> {
    let p = promotes_to_table()[(pt as usize).min(511)];
    if p == 0 { None } else { Some(p) }
}

/// Whether a piece type has any promotion available at all.
#[inline]
pub fn can_promote(pt: u16) -> bool {
    CAN_PROMOTE_TABLE[(pt as usize).min(511)]
}

pub fn movement(pt: u16) -> &'static Movement {
    let s = store();
    if pt == 0 || pt as usize > s.count {
        static EMPTY: OnceLock<Movement> = OnceLock::new();
        return EMPTY.get_or_init(Movement::empty);
    }
    &s.movements[pt as usize]
}

pub fn find_by_abbrev(ab: &str) -> Option<u16> {
    store().abbrev_to_id.get(ab).copied()
}

/// Piece id of the King ("K"), resolved at compile time.
///
/// [`king_square`](crate::board::Board::king_square) used to call
/// `find_by_abbrev("K")` on every static evaluation (twice, once per
/// colour), which meant a `HashMap` lookup and a string hash per node. The
/// piece definitions are a `const` table, so the id is computed by `const`
/// evaluation into a named constant and the hot path has no lazy-init check
/// and no runtime scan.
pub const KING_ID: Option<u16> = defs::abbrev_index("K");

#[inline]
pub const fn king_id() -> Option<u16> {
    KING_ID
}

pub fn num_piece_types() -> usize {
    PIECE_DEFS.len()
}

/// Pieces that MUST promote when reaching the farthest rank (forward-only pieces).
const FORCED_PROMO_ABBREVS: &[&str] = &[
    "P",  // Pawn
    "SG", // Stone General
    "I",  // Iron General
    "D",  // Dog
    "GN", // Wood General
    "L",  // Incense Chariot (Lance)
    "OC", // Ox Chariot
    "TG", // Fierce Tiger
];

/// Check if this piece type MUST promote at the farthest rank.
pub fn must_promote_at_far_rank(pt: u16) -> bool {
    must_promote_far_table()[(pt as usize).min(511)]
}

// ============================================================
// Betza Parser (same logic as Python version)
// ============================================================
/// Parse one Betza atom into slide/jump deltas.
fn parse_betza_atom(
    atom: char,
    range_val: Option<u8>,
    modifier: &str,
    slides: &mut Vec<SlideDir>,
    jumps: &mut Vec<JumpDelta>,
) {
    match atom {
        'W' | 'F' | 'K' | 'R' | 'B' | 'Q' => {
            let (base_dirs, base_range) = match atom {
                'W' => (&[N, E, S, W][..], 1u8),
                'F' => (&[NE, SE, SW, NW][..], 1),
                'K' => (&[N, NE, E, SE, S, SW, W, NW][..], 1),
                'R' => (&[N, E, S, W][..], 0),
                'B' => (&[NE, SE, SW, NW][..], 0),
                'Q' => (&[N, NE, E, SE, S, SW, W, NW][..], 0),
                _ => unreachable!(),
            };
            let eff_range = range_val.unwrap_or(base_range);
            let mod_dirs = get_mod_dirs(modifier);
            for &d in base_dirs {
                if mod_dirs & (1 << d) != 0 {
                    slides.push((d as u8, eff_range));
                }
            }
        }
        'D' | 'A' | 'N' | 'H' | 'G' => {
            let base_jumps: &[JumpDelta] = match atom {
                'D' => &[(-2, 0), (0, 2), (2, 0), (0, -2)],
                'A' => &[(-2, 2), (2, 2), (2, -2), (-2, -2)],
                'N' => &[
                    (-2, 1),
                    (-2, -1),
                    (-1, 2),
                    (-1, -2),
                    (1, 2),
                    (1, -2),
                    (2, 1),
                    (2, -1),
                ],
                'H' => &[(-3, 0), (0, 3), (3, 0), (0, -3)],
                'G' => &[(-3, 3), (3, 3), (3, -3), (-3, -3)],
                _ => unreachable!(),
            };
            for &(dr, dc) in base_jumps {
                if jump_matches(dr, dc, modifier, atom) {
                    jumps.push((dr, dc));
                }
            }
        }
        _ => {}
    }
}

/// Merge Betza slides, keeping the longest range per direction.
fn merge_betza_slides(slides: &[SlideDir]) -> Vec<SlideDir> {
    let mut best = [0u8; 8]; // 0 means not present
    let mut present = [false; 8];
    for &(d, r) in slides {
        let di = d as usize;
        if !present[di] || r == 0 || (best[di] != 0 && r > best[di]) {
            best[di] = r;
            present[di] = true;
        }
    }
    (0..8)
        .filter(|&d| present[d])
        .map(|d| (d as u8, best[d]))
        .collect()
}

fn parse_betza(notation: &str) -> Option<Movement> {
    if notation.contains('(') {
        return None;
    }

    let bytes = notation.as_bytes();
    let n = bytes.len();
    let mut slides = Vec::new();
    let mut jumps = Vec::new();
    let mut i = 0;

    while i < n {
        // Collect lowercase modifier
        let mod_start = i;
        while i < n && bytes[i].is_ascii_lowercase() {
            i += 1;
        }
        let modifier = &notation[mod_start..i];
        if i >= n {
            break;
        }

        let atom = bytes[i] as char;
        i += 1;

        // Collect digit suffix
        let dig_start = i;
        while i < n && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let range_val: Option<u8> = if dig_start < i {
            notation[dig_start..i].parse().ok()
        } else {
            None
        };

        parse_betza_atom(atom, range_val, modifier, &mut slides, &mut jumps);
    }

    let merged = merge_betza_slides(&slides);

    Some(Movement {
        slides: merged,
        jumps,
        hook: None,
        area: 0,
        range_capture: Vec::new(),
        igui: false,
    })
}

fn get_mod_dirs(modifier: &str) -> u16 {
    if modifier.is_empty() {
        return 0xFF;
    } // all 8 directions
    let bytes = modifier.as_bytes();
    let mut dirs: u16 = 0;
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() {
            let pair = &modifier[i..i + 2];
            match pair {
                "fl" => {
                    dirs |= 1 << NW;
                    i += 2;
                    continue;
                }
                "fr" => {
                    dirs |= 1 << NE;
                    i += 2;
                    continue;
                }
                "bl" => {
                    dirs |= 1 << SW;
                    i += 2;
                    continue;
                }
                "br" => {
                    dirs |= 1 << SE;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        match bytes[i] {
            b'f' => dirs |= (1 << N) | (1 << NE) | (1 << NW),
            b'b' => dirs |= (1 << S) | (1 << SE) | (1 << SW),
            b'l' => dirs |= (1 << W) | (1 << NW) | (1 << SW),
            b'r' => dirs |= (1 << E) | (1 << NE) | (1 << SE),
            b's' => dirs |= (1 << E) | (1 << W),
            b'v' => dirs |= (1 << N) | (1 << S),
            _ => {}
        }
        i += 1;
    }
    dirs
}

fn jump_matches(dr: i8, dc: i8, modifier: &str, atom: char) -> bool {
    if modifier.is_empty() {
        return true;
    }
    if atom == 'N' {
        let narrow = dr.unsigned_abs() > dc.unsigned_abs();
        return match modifier {
            "ff" => dr < 0 && narrow,
            "bb" => dr > 0 && narrow,
            "fs" => dr < 0 && !narrow,
            "bs" => dr > 0 && !narrow,
            "f" => dr < 0,
            "b" => dr > 0,
            "v" => narrow,
            "s" => !narrow,
            _ => true,
        };
    }
    for b in modifier.bytes() {
        match b {
            b'f' if dr < 0 => return true,
            b'b' if dr > 0 => return true,
            b'l' if dc < 0 => return true,
            b'r' if dc > 0 => return true,
            b's' if dr == 0 => return true,
            b'v' if dc == 0 => return true,
            _ => {}
        }
    }
    false
}

// ============================================================
// Manual movement overrides for complex pieces
// ============================================================
/// Precomputed movement vectors shared by the manual piece table.
mod manual;
use manual::manual_movement;

fn init_store() -> PieceStore {
    let count = PIECE_DEFS.len();
    let mut abbrev_to_id = HashMap::new();
    let mut movements = vec![Movement::empty()]; // index 0 unused
    let mut promo = vec![0u16]; // index 0 unused

    for (i, def) in PIECE_DEFS.iter().enumerate() {
        let id = (i + 1) as u16;
        abbrev_to_id.insert(def.abbrev.to_string(), id);
    }

    for def in PIECE_DEFS {
        // Movement
        let mv = if let Some(manual) = manual_movement(def.abbrev) {
            manual
        } else if let Some(betza) = def.betza {
            parse_betza(betza).unwrap_or_else(Movement::empty)
        } else {
            Movement::empty()
        };
        movements.push(mv);

        // Promotion
        let promo_id = def
            .promotes_to
            .and_then(|ab| abbrev_to_id.get(ab))
            .copied()
            .unwrap_or(0);
        promo.push(promo_id);
    }

    PieceStore {
        count,
        abbrev_to_id,
        movements,
        promotes_to: promo,
    }
}

// ============================================================
// Initial board setup
// ============================================================
pub const SETUP_RANKS: [&str; 12] = [
    "L  TS RR W  DM ML LO BC HR FR ED CD FT Q  RS LG G  K  CP G  RG RS Q  FT WO ED FR HR BC LO MR DM W  RR WT L",
    "RV WE TD FS CO RA FO MS RP RU SS GR RT BA BD WR S  NK DE S  GU YA BA RT GR SS RU RP MS FO RA CO FS TD FG RV",
    "GC SI RN RW BG RO LT LE BO WD FP RB OK PC WA FI C  KM PM C  FI WA PC OK RB FP WD BO RI TT RO BG RW RN SI GC",
    "SV VE N  PI CG PG H  O  CN SA SR GL LN CT GS VD WL GG VG WL VD GS CT LN GL SR SA CN O  H  PG CG PI N  VE SV",
    "CI CE B  R  WF FC MF VT SO LS CL CR RH HE VO GD GO DV DS GO GD VO HE RH CR CL LS SO VT MF FC WF R  B  CE CI",
    "WC WH DL SM PR WB FL EG FD PS FY ST BI WG F  KR CA GT LL HM PH F  WG BI ST FY PS FD EG FL WB PR SM DR WH WC",
    "TC VW SX DO FH VB AB EW WI CK OM CC WS ES VS NT TF PE MT TF NT VS SU NB CC OM CK WI EW AB VB FH DO SX VW TC",
    "EC BL EB HO OW CM CS SW BM BT OC SF BB OR SQ SN RD LI FE RD SN SQ OR BB SF OC BT BM SW CS CM OW HO EB VI EC",
    "CH SL VR WN RE M  SD HS GN OS EA BS SG LP T  BE I  GM GE I  BE T  LP SG BS EA OS GN HS SD M  RE WN VR SL CH",
    "LC MK VM OX LB VP VH BN DH DK SE HF EL SP VL TG SC LD DG SC TG VL SP EL HF SE DK DH BN VH VP LB OX VM MK RC",
    "P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P  P",
    ".  .  .  .  .  D  .  .  .  .  GB .  .  .  .  D  .  .  .  .  .  .  .  D  .  .  .  .  GB .  .  .  .  D  .  .",
];

pub fn parse_setup_rank(rank_str: &str) -> Vec<Option<u16>> {
    let s = store();
    rank_str
        .split_whitespace()
        .map(|tok| {
            if tok == "." {
                None
            } else {
                s.abbrev_to_id.get(tok).copied()
            }
        })
        .collect()
}

// ============================================================
