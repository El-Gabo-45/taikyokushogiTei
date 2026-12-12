#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_lossless,
    clippy::type_complexity
)]
// The integer/float casts above are intentionally allowed: every cast in this
// module operates on provably-bounded values (square indices < 1296, direction
// indices 0..7, small enums, eval scores), so truncation/sign/wrap/precision
// warnings would only produce noise.

//! Bitboard attack generation for Taikyoku Shogi.
//!
//! The core cost in `movegen::generate_pseudo_legal_moves` is walking every
//! piece and, for each, iterating its `Movement` Vecs (heap reads) plus
//! per-jump bounds checks. On a 36×36 board with ~400 pieces that's
//! O(pieces × `movement_vectors`) pointer chases and divisions.
//!
//! This module precomputes, per (`piece_type`, color), a **compact relative
//! attack template** in flat arrays (no heap Vecs):
//! - `jumps[(dr, dc); N]` — non-sliding deltas (jumps, steps, area, igui)
//! - `slides[(dir, max_range); N]` — sliding move specifiers
//!
//! The generation then avoids `pieces::movement()` heap reads for the ~90%
//! of piece types that are simple jumps/steps/slides. Special pieces
//! (hooks, range-capturers, lion mid-captures) still fall back to
//! `pieces::movement` for correctness.
//!
//! Reference: docx §5.3 "Bitboards y Estructuras de Datos Incrementales" —
//! template-based generation scales with the board perimeter, not the area.

use crate::board::Board;
use crate::pieces;
use crate::types::{
    BLACK, BOARD_SIZE, Cell, EMPTY_CELL, INVALID_SQ, Movement, NUM_DIRS, NUM_SQUARES, RayTable,
    cell_color, cell_piece, get_deltas, ray_table, step_sq,
};
use std::sync::OnceLock;

const MAX_JUMP_DELTAS: usize = 32;
const MAX_SLIDES: usize = 10;

/// Side of the 7×7 delta grid used by [`JUMP_VALID`]. Taikyoku jump atoms
/// reach up to three files/ranks (e.g. the knight-like `(1, 2)` and
/// `(3, 3)` jumps), so the grid covers `dr, dc ∈ [-3, 3]`:
/// `(dr + 3) * GRID + (dc + 3)`.
const DELTA_GRID: usize = 7;
const DELTA_OFFSET: i32 = 3;

/// Encode a `(dr, dc)` delta as an index into the 7×7 grid.
///
/// The movement database never exceeds a Chebyshev distance of three (the
/// largest jump atom is `(3, 3)`). Asserting here keeps a future out-of-range
/// atom from silently indexing the wrong square's slice of [`JUMP_VALID`];
/// this runs once while the templates are built.
#[inline]
const fn delta_code(dr: i32, dc: i32) -> u8 {
    assert!(dr >= -DELTA_OFFSET && dr <= DELTA_OFFSET);
    assert!(dc >= -DELTA_OFFSET && dc <= DELTA_OFFSET);
    (((dr + DELTA_OFFSET) * DELTA_GRID as i32) + (dc + DELTA_OFFSET)) as u8
}

/// Per-square bitmask of the delta codes (see [`delta_code`]) whose landing
/// square stays on the board.
///
/// The flat jump loops used to index a per-square table of absolute
/// destinations (127 KB) and later of signed offsets (63 KB); both are far
/// larger than L1 and were re-fetched for every piece on every node. This
/// mask is 10 KB, and combined with [`JUMP_DELTA`] it still resolves a
/// landing square with two L1-resident loads and no bounds comparisons.
static JUMP_VALID: [u64; NUM_SQUARES] = const {
    let mut valid = [0u64; NUM_SQUARES];
    let mut sq = 0usize;
    while sq < NUM_SQUARES {
        let r = (sq / BOARD_SIZE) as i32;
        let c = (sq % BOARD_SIZE) as i32;
        let mut dr = -DELTA_OFFSET;
        while dr <= DELTA_OFFSET {
            let mut dc = -DELTA_OFFSET;
            while dc <= DELTA_OFFSET {
                let nr = r + dr;
                let nc = c + dc;
                if nr >= 0 && nr < BOARD_SIZE as i32 && nc >= 0 && nc < BOARD_SIZE as i32 {
                    valid[sq] |= 1u64 << delta_code(dr, dc);
                }
                dc += 1;
            }
            dr += 1;
        }
        sq += 1;
    }
    valid
};

/// Square offset (`dr * BOARD_SIZE + dc`) of each delta code.
///
/// Every movement atom is within Chebyshev distance three, so the offset is
/// at most `3 * 36 + 3 = 111` and fits `i8`.
static JUMP_DELTA: [i8; DELTA_GRID * DELTA_GRID] = const {
    let mut delta = [0i8; DELTA_GRID * DELTA_GRID];
    let mut dr = -DELTA_OFFSET;
    while dr <= DELTA_OFFSET {
        let mut dc = -DELTA_OFFSET;
        while dc <= DELTA_OFFSET {
            delta[delta_code(dr, dc) as usize] = (dr * BOARD_SIZE as i32 + dc) as i8;
            dc += 1;
        }
        dr += 1;
    }
    delta
};

/// Destination of a jump from `sq` with `code` and its precomputed `delta`,
/// or `None` if it leaves the board.
#[inline]
fn jump_dest(sq: usize, code: u8, delta: i8) -> Option<usize> {
    if JUMP_VALID[sq] & (1u64 << code) == 0 {
        return None;
    }
    Some((sq as isize + isize::from(delta)) as usize)
}

/// Read a board cell without the per-access bounds check.
///
/// Every square handled by the generators is either a table entry (ray /
/// jump destination) or comes from the compact piece list, so it is always
/// `< NUM_SQUARES`; the check is pure overhead in the hottest loops.
#[allow(clippy::inline_always)] // tiny hot-path accessor: force-inline is the point.
#[inline(always)]
pub(crate) fn cell_at(board: &Board, sq: usize) -> Cell {
    debug_assert!(sq < crate::types::NUM_SQUARES);
    // SAFETY: callers only pass board squares (see the contract above).
    unsafe { *board.cells.get_unchecked(sq) }
}

/// The moving side's compact piece-square list, as a slice.
///
/// Iterating the slice lets the generator avoid an indexed bounds check per
/// piece; `piece_list_len` is maintained ≤ `MAX_PIECES_PER_SIDE` by
/// apply/undo and the side is always 0 or 1.
#[allow(clippy::inline_always)] // tiny hot-path accessor: force-inline is the point.
#[inline(always)]
pub(crate) fn moving_piece_list(board: &Board, color: u8) -> &[u16] {
    let c = color as usize & 1;
    // SAFETY: `c` is 0 or 1 and the prefix length is the maintained list len.
    unsafe {
        board
            .piece_list
            .get_unchecked(c)
            .get_unchecked(..*board.piece_list_len.get_unchecked(c))
    }
}

/// Bounds-check-free `(piece, color)` template lookup.
///
/// The template table has one entry per piece ID (0..=511) and the side to
/// move is always 0 or 1, so both indices are in range by construction.
#[allow(clippy::inline_always)] // tiny hot-path accessor: force-inline is the point.
#[inline(always)]
pub(crate) fn template_for(t: &[[Template; 2]], pt: u16, color: u8) -> &Template {
    debug_assert!((pt as usize) < t.len());
    // SAFETY: see the contract above.
    unsafe {
        t.get_unchecked(pt as usize)
            .get_unchecked(color as usize & 1)
    }
}

/// Jump atoms of a template without the slice bounds checks that the compiler
/// cannot prove away from the `u8` count fields.
#[allow(clippy::inline_always)] // tiny hot-path accessor: force-inline is the point.
#[inline(always)]
fn jump_atoms(t: &Template) -> (&[u8], &[i8]) {
    let n = t.n_jumps as usize;
    debug_assert!(n <= MAX_JUMP_DELTAS);
    // SAFETY: `build_template` never stores more than MAX_JUMP_DELTAS atoms.
    unsafe { (t.jumps.get_unchecked(..n), t.jump_deltas.get_unchecked(..n)) }
}

/// Slide atoms of a template, with the same unchecked-slice rationale.
#[allow(clippy::inline_always)] // tiny hot-path accessor: force-inline is the point.
#[inline(always)]
fn slide_atoms(t: &Template) -> &[(u8, u8)] {
    let n = t.n_slides as usize;
    debug_assert!(n <= MAX_SLIDES);
    // SAFETY: `build_template` never stores more than MAX_SLIDES atoms.
    unsafe { t.slides.get_unchecked(..n) }
}

/// Store a jump atom as both its validation code and its square offset, so
/// the hot generator reads the offset from the template instead of the
/// 49-byte global table.
#[inline]
fn set_jump(t: &mut Template, ti: usize, dr: i32, dc: i32) {
    let code = delta_code(dr, dc);
    t.jumps[ti] = code;
    t.jump_deltas[ti] = JUMP_DELTA[code as usize];
}

/// Flat movement template per (`piece_type`, color). Only valid for pieces
/// whose moves are pure jumps/steps/slides/area/igui (no hook, no
/// `range_capture`, no lion mid-capture). `valid=false` → must use fallback.
#[derive(Clone, Copy)]
pub struct Template {
    /// Delta codes (see [`delta_code`]) for non-sliding destinations.
    pub jumps: [u8; MAX_JUMP_DELTAS],
    /// Square offset (`dr * BOARD_SIZE + dc`) for each entry of `jumps`.
    pub jump_deltas: [i8; MAX_JUMP_DELTAS],
    pub n_jumps: u8,
    pub slides: [(u8, u8); MAX_SLIDES],
    pub n_slides: u8,
    pub has_igui: bool,
    pub area: u8,
    pub valid: bool,
    /// True when the template's jump/step/slide atoms can reach the same
    /// destination square, so the per-piece move range needs the
    /// sort-and-dedup pass. `false` for the ~91% of piece types whose atoms
    /// are disjoint, letting the generators skip that pass entirely.
    pub needs_dedup: bool,
}

const fn empty_template() -> Template {
    Template {
        jumps: [0; MAX_JUMP_DELTAS],
        jump_deltas: [0; MAX_JUMP_DELTAS],
        n_jumps: 0,
        slides: [(0, 0); MAX_SLIDES],
        n_slides: 0,
        has_igui: false,
        area: 0,
        valid: false,
        needs_dedup: false,
    }
}

static TEMPLATES: OnceLock<Box<[[Template; 2]]>> = OnceLock::new();

/// Pieces that need the generic `pieces::movement` fallback path (hooks,
/// range-capturers, lion mid-captures) have no precomputed template.
fn is_special_movement(mv: &Movement) -> bool {
    mv.hook.is_some() || !mv.range_capture.is_empty() || (mv.area >= 2 && !mv.jumps.is_empty())
}

/// Append the area-movement deltas (radius 1 or 2) to a template.
fn add_area_jumps(t: &mut Template, mv: &Movement, ti: &mut usize) {
    if mv.area == 0 {
        return;
    }
    for dr in -2i8..=2 {
        for dc in -2i8..=2 {
            if dr == 0 && dc == 0 {
                continue;
            }
            if dr.abs() > 1 && mv.area < 2 {
                continue;
            }
            if dc.abs() > 1 && mv.area < 2 {
                continue;
            }
            if *ti >= MAX_JUMP_DELTAS {
                break;
            }
            set_jump(t, *ti, i32::from(dr), i32::from(dc));
            *ti += 1;
        }
    }
}

/// Build one colour's flat template from a movement descriptor.
fn build_template(mv: &Movement, color: u8) -> Template {
    let mut t = empty_template();
    let flip: i8 = if color == BLACK { 1 } else { -1 };
    let mut ti = 0usize;

    // Jumps.
    for &(jdr, jdc) in &mv.jumps {
        if ti >= MAX_JUMP_DELTAS {
            break;
        }
        let (dr, dc) = (jdr * flip, jdc * flip);
        set_jump(&mut t, ti, i32::from(dr), i32::from(dc));
        ti += 1;
    }

    // Steps (range == 1 slides).
    for &(dir, max_range) in &mv.slides {
        if max_range == 1 && ti < MAX_JUMP_DELTAS {
            let (dr, dc) = get_deltas(dir as usize, color);
            set_jump(&mut t, ti, dr, dc);
            ti += 1;
        }
    }

    // Area: radius-1 or radius-2 squares (no mid-capture since those are
    // excluded above; pure distance-1/2 jumps).
    add_area_jumps(&mut t, mv, &mut ti);
    t.n_jumps = ti as u8;

    // Slides.
    let mut si = 0usize;
    for &(dir, max_range) in &mv.slides {
        if max_range == 1 {
            continue;
        }
        if si >= MAX_SLIDES {
            break;
        }
        t.slides[si] = (dir, max_range);
        si += 1;
    }
    t.n_slides = si as u8;

    t.has_igui = mv.igui;
    t.area = mv.area;
    t.valid = true;
    t.needs_dedup = template_needs_dedup(&t, color);
    t
}

/// Return whether any two atoms of `t` can land on the same square.
///
/// The check uses the unbounded delta sets: board edges only ever truncate a
/// slide, never add a destination, so disjoint unbounded sets guarantee
/// disjoint real move lists. Area/steps that coincide with a slider's first
/// step are the common overlap; most piece types have none.
fn template_needs_dedup(t: &Template, color: u8) -> bool {
    fn note(seen: &mut Vec<(i32, i32)>, dr: i32, dc: i32) -> bool {
        if seen.iter().any(|&(r, c)| r == dr && c == dc) {
            return true;
        }
        seen.push((dr, dc));
        false
    }

    let mut seen: Vec<(i32, i32)> = Vec::with_capacity(MAX_JUMP_DELTAS + MAX_SLIDES * BOARD_SIZE);
    for &code in &t.jumps[..t.n_jumps as usize] {
        let dr = i32::from(code) / DELTA_GRID as i32 - DELTA_OFFSET;
        let dc = i32::from(code) % DELTA_GRID as i32 - DELTA_OFFSET;
        if note(&mut seen, dr, dc) {
            return true;
        }
    }
    for &(dir, max_range) in &t.slides[..t.n_slides as usize] {
        let range = if max_range == 0 {
            BOARD_SIZE as i32 - 1
        } else {
            i32::from(max_range)
        };
        let (dr, dc) = get_deltas(dir as usize, color);
        for step in 1..=range {
            if note(&mut seen, dr * step, dc * step) {
                return true;
            }
        }
    }
    false
}

fn build_templates() -> Box<[[Template; 2]]> {
    let mut table: Vec<[Template; 2]> = Vec::with_capacity(512);
    table.push([empty_template(); 2]); // index 0 unused
    for pt in 1..=511u16 {
        let mv = pieces::movement(pt);
        let mut entry = [empty_template(); 2];
        if !is_special_movement(mv) {
            for color in 0..2u8 {
                entry[color as usize] = build_template(mv, color);
            }
        }
        table.push(entry);
    }
    table.into_boxed_slice()
}

pub fn templates() -> &'static [[Template; 2]] {
    TEMPLATES.get_or_init(build_templates)
}

/// Generate tactical (capture / igui / mid-capture) moves into a
/// caller-owned buffer, in one pass over the moving side's pieces.
///
/// This is the fast template generator used by the search (root and interior
/// nodes): for each piece it walks the flat attack template, checking
/// occupancy for slides and enemy occupancy for jumps. Non-capturing
/// promotions are intentionally left to the quiet stage (exactly like the old
/// filtered capture generator), so the two stages stay disjoint. Pieces with
/// hooks, range capture or lion area moves use the canonical generator and
/// keep only their tactical subset.
///
/// Shared context for generating a piece's tactical captures.
struct CaptureGen<'a> {
    board: &'a Board,
    templates: &'a [[Template; 2]],
    /// Resolved once per generation: looking it up per piece was a visible
    /// slice of the capture generator's profile (one `OnceLock` acquire per
    /// piece on every node).
    rt: &'a RayTable,
    /// Same rationale as `rt`: special pieces need the jump table for their
    /// canonical fallback, and resolving it per piece showed up in profiles.
    jt: &'a [crate::movegen::JumpDestTable],
    moves: &'a mut Vec<crate::types::Move>,
}

impl CaptureGen<'_> {
    /// Hooks, range-capturers and lion mid-captures are rare enough that the
    /// canonical generator is used and the result compacted to the tactical
    /// subset. The old hand-written per-atom capture path duplicated that
    /// logic and silently dropped the ordinary slide/jump captures of these
    /// pieces (only their hook/range/lion atoms were emitted).
    fn special(&mut self, sq: usize, pt: u16, color: u8, start: usize) {
        let mv = crate::pieces::movement(pt);
        crate::movegen::gen_special_into(
            self.moves, self.board, sq, pt, color, mv, self.rt, self.jt,
        );

        // Pure range-capturers (no slides/jumps/hooks/area/igui) need neither
        // pass: in `Captures` mode every move the range sweep emits is already
        // tactical (an occupied landing square or an empty sweep that has
        // captured something), and each destination square appears at most
        // once per direction, so the filtered range is exactly the generated
        // range and contains no duplicate effects.
        let range_only = !mv.range_capture.is_empty()
            && mv.jumps.is_empty()
            && mv.slides.is_empty()
            && mv.hook.is_none()
            && mv.area == 0
            && !mv.igui;
        if range_only {
            return;
        }

        let mut write = start;
        for read in start..self.moves.len() {
            let m = self.moves[read];
            if m.captured_piece != 0 || m.mid_piece != 0 || m.caps_value != 0 {
                if write != read {
                    self.moves[write] = m;
                }
                write += 1;
            }
        }
        self.moves.truncate(write);
        crate::movegen::dedup_piece_range(self.moves, start);
    }

    /// Flat template: jumps/steps/area, sliders and igui.
    fn flat(&mut self, sq: usize, pt: u16, color: u8, tmpl: &Template) {
        // Jumps/steps/area: only capture if target is an enemy piece.
        let (codes, deltas) = jump_atoms(tmpl);
        for (&code, &delta) in codes.iter().zip(deltas) {
            let Some(nsq) = jump_dest(sq, code, delta) else {
                continue;
            };
            let target = cell_at(self.board, nsq);
            if target != EMPTY_CELL && cell_color(target) != color {
                push_move(
                    self.moves,
                    PushCtx {
                        from: sq as u16,
                        to: nsq as u16,
                        pt,
                        color,
                        target,
                    },
                );
            }
        }

        // Sliders: walk rays (occupancy-dependent blocking).
        for &(dir, max_range) in slide_atoms(tmpl) {
            walk_ray_captures(
                RayCtx {
                    board: self.board,
                    rt: self.rt,
                    sq,
                    pt,
                    color,
                    dir: dir as usize,
                    max_range,
                },
                self.moves,
            );
        }

        // Igui (capture in place).
        if tmpl.has_igui {
            for d in 0..NUM_DIRS {
                if let Some(nsq) = step_sq(sq, d, color) {
                    let target = cell_at(self.board, nsq);
                    if target != EMPTY_CELL && cell_color(target) != color {
                        push_move_igui(
                            self.moves,
                            IguiPushCtx {
                                from: sq as u16,
                                victim_sq: nsq,
                                pt,
                                color,
                                target,
                            },
                        );
                    }
                }
            }
        }
    }
}

pub fn generate_captures_bb_into(moves: &mut Vec<crate::types::Move>, board: &Board) {
    moves.clear();
    let color = board.side_to_move;
    let mut cg = CaptureGen {
        board,
        templates: templates(),
        rt: ray_table(),
        jt: crate::movegen::jump_table(),
        moves,
    };

    for &sq16 in moving_piece_list(board, color) {
        let sq = sq16 as usize;
        // The piece list is compact by construction: `piece_list_len` excludes
        // the `INVALID_SQ` tail left by swap-remove, and every live entry names
        // a non-empty cell. The old defensive skips here were dead work on
        // every node; keep them as assertions and index the table directly.
        debug_assert_ne!(sq, INVALID_SQ as usize);
        let cell = cell_at(board, sq);
        debug_assert_ne!(cell, EMPTY_CELL);
        let pt = cell_piece(cell);
        debug_assert!((pt as usize) < 512);
        let start = cg.moves.len();
        let tmpl = template_for(cg.templates, pt, color);

        if !tmpl.valid {
            cg.special(sq, pt, color, start);
            continue;
        }
        cg.flat(sq, pt, color, tmpl);
        if tmpl.needs_dedup {
            crate::movegen::dedup_piece_range(cg.moves, start);
        }
    }
}

#[derive(Clone, Copy)]
struct RayCtx<'a> {
    board: &'a Board,
    rt: &'a RayTable,
    sq: usize,
    pt: u16,
    color: u8,
    dir: usize,
    max_range: u8,
}

#[derive(Clone, Copy)]
pub struct FastCtx<'a> {
    pub board: &'a Board,
    pub sq: usize,
    pub pt: u16,
    pub color: u8,
    pub tmpl: &'a Template,
    pub rt: &'a RayTable,
}

#[derive(Clone, Copy)]
struct PushCtx {
    from: u16,
    to: u16,
    pt: u16,
    color: u8,
    target: Cell,
}

#[derive(Clone, Copy)]
struct IguiPushCtx {
    from: u16,
    victim_sq: usize,
    pt: u16,
    color: u8,
    target: Cell,
}

#[inline]
fn walk_ray_captures(ctx: RayCtx<'_>, moves: &mut Vec<crate::types::Move>) {
    let (board, rt, sq, pt, color, dir, max_range) = (
        ctx.board,
        ctx.rt,
        ctx.sq,
        ctx.pt,
        ctx.color,
        ctx.dir,
        ctx.max_range,
    );
    let ray = rt.ray_for_color(sq, dir, color);
    let limit = if max_range == 0 {
        ray.len()
    } else {
        (max_range as usize).min(ray.len())
    };
    debug_assert!(limit <= ray.len());
    // SAFETY: `limit` never exceeds `ray.len()` (see above).
    for &rsq_raw in unsafe { ray.get_unchecked(..limit) } {
        let rsq = rsq_raw as usize;
        let target = cell_at(board, rsq);
        if target == EMPTY_CELL {
            // Quiet move: the quiet stage generates it (including promotions).
            continue;
        }
        if cell_color(target) != color {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: rsq as u16,
                    pt,
                    color,
                    target,
                },
            );
        }
        break;
    }
}

/// Fast path for a single non-special piece. Generates jump/step/slide/area/
/// igui moves into `moves` using the flat template `tmpl`.
pub fn fast_piece(ctx: FastCtx<'_>, moves: &mut Vec<crate::types::Move>) {
    let (board, sq, pt, color, tmpl, rt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.tmpl, ctx.rt);
    let (codes, deltas) = jump_atoms(tmpl);
    for (&code, &delta) in codes.iter().zip(deltas) {
        let Some(nsq) = jump_dest(sq, code, delta) else {
            continue;
        };
        let target = cell_at(board, nsq);
        if target == EMPTY_CELL {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: nsq as u16,
                    pt,
                    color,
                    target: EMPTY_CELL,
                },
            );
        } else if cell_color(target) != color {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: nsq as u16,
                    pt,
                    color,
                    target,
                },
            );
        }
    }

    for &(dir, max_range) in slide_atoms(tmpl) {
        walk_ray(
            RayCtx {
                board,
                rt,
                sq,
                pt,
                color,
                dir: dir as usize,
                max_range,
            },
            moves,
        );
    }

    if tmpl.has_igui {
        for d in 0..NUM_DIRS {
            if let Some(nsq) = step_sq(sq, d, color) {
                let target = cell_at(board, nsq);
                if target != EMPTY_CELL && cell_color(target) != color {
                    push_move_igui(
                        moves,
                        IguiPushCtx {
                            from: sq as u16,
                            victim_sq: nsq,
                            pt,
                            color,
                            target,
                        },
                    );
                }
            }
        }
    }
}

#[inline]
fn push_move(moves: &mut Vec<crate::types::Move>, ctx: PushCtx) {
    let from = ctx.from;
    let to = ctx.to;
    let pt = ctx.pt;
    let color = ctx.color;
    let target = ctx.target;
    // Delegate to the shared move builder so promotion variants are
    // generated identically in the fast and slow paths.
    crate::movegen::add_move(
        moves,
        crate::movegen::AddMoveCtx {
            from,
            to,
            pt,
            color,
            target,
        },
    );
}

#[inline]
fn push_move_igui(moves: &mut Vec<crate::types::Move>, ctx: IguiPushCtx) {
    let from = ctx.from;
    let victim_sq = ctx.victim_sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let target = ctx.target;
    crate::movegen::add_igui_move(
        moves,
        crate::movegen::IguiCtx {
            sq: from as usize,
            victim_sq,
            pt,
            color,
            target,
        },
    );
}

#[inline]
fn walk_ray(ctx: RayCtx<'_>, moves: &mut Vec<crate::types::Move>) {
    let (board, rt, sq, pt, color, dir, max_range) = (
        ctx.board,
        ctx.rt,
        ctx.sq,
        ctx.pt,
        ctx.color,
        ctx.dir,
        ctx.max_range,
    );
    let ray = rt.ray_for_color(sq, dir, color);
    let limit = if max_range == 0 {
        ray.len()
    } else {
        (max_range as usize).min(ray.len())
    };
    debug_assert!(limit <= ray.len());
    // SAFETY: `limit` never exceeds `ray.len()` (see above).
    for &rsq_raw in unsafe { ray.get_unchecked(..limit) } {
        let rsq = rsq_raw as usize;
        let target = cell_at(board, rsq);
        if target == EMPTY_CELL {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: rsq as u16,
                    pt,
                    color,
                    target: EMPTY_CELL,
                },
            );
        } else if cell_color(target) != color {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: rsq as u16,
                    pt,
                    color,
                    target,
                },
            );
            break;
        } else {
            break;
        }
    }
}

/// Like [`walk_ray`] but only emits non-capturing (quiet) moves: stops at the
/// first occupied square of either color, never emits captures.
#[inline]
fn walk_ray_quiets(ctx: RayCtx<'_>, moves: &mut Vec<crate::types::Move>) {
    let (board, rt, sq, pt, color, dir, max_range) = (
        ctx.board,
        ctx.rt,
        ctx.sq,
        ctx.pt,
        ctx.color,
        ctx.dir,
        ctx.max_range,
    );
    let ray = rt.ray_for_color(sq, dir, color);
    let limit = if max_range == 0 {
        ray.len()
    } else {
        (max_range as usize).min(ray.len())
    };
    debug_assert!(limit <= ray.len());
    // SAFETY: `limit` never exceeds `ray.len()` (see above).
    for &rsq_raw in unsafe { ray.get_unchecked(..limit) } {
        let rsq = rsq_raw as usize;
        let target = cell_at(board, rsq);
        if target == EMPTY_CELL {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: rsq as u16,
                    pt,
                    color,
                    target: EMPTY_CELL,
                },
            );
        } else {
            // Occupied square (friendly or enemy) blocks a quiet slide.
            break;
        }
    }
}

/// Fast path for a single non-special piece: quiets only.
///
/// Like [`fast_piece`] but never emits captures — used by the search's quiet
/// stage (Stage 2) so it does not regenerate captures already searched in
/// Stage 1.
pub fn fast_piece_quiets(ctx: FastCtx<'_>, moves: &mut Vec<crate::types::Move>) {
    let (board, sq, pt, color, tmpl, rt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.tmpl, ctx.rt);
    // Jumps/steps/area: only quiet when target is empty.
    let (codes, deltas) = jump_atoms(tmpl);
    for (&code, &delta) in codes.iter().zip(deltas) {
        let Some(nsq) = jump_dest(sq, code, delta) else {
            continue;
        };
        let target = cell_at(board, nsq);
        if target == EMPTY_CELL {
            push_move(
                moves,
                PushCtx {
                    from: sq as u16,
                    to: nsq as u16,
                    pt,
                    color,
                    target: EMPTY_CELL,
                },
            );
        }
    }

    // Sliders: walk rays, stop at first occupancy.
    for &(dir, max_range) in slide_atoms(tmpl) {
        walk_ray_quiets(
            RayCtx {
                board,
                rt,
                sq,
                pt,
                color,
                dir: dir as usize,
                max_range,
            },
            moves,
        );
    }

    // Igui is capture-only: nothing to emit for quiets.
}
