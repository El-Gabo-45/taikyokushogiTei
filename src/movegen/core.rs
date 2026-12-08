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

use crate::board::Board;
use crate::pieces;
use crate::types::{
    BLACK, BOARD_SIZE, Cell, E, EMPTY_CELL, HookType, INVALID_SQ, Move, Movement, N, NE, NUM_DIRS,
    NUM_SQUARES, NW, RayTable, S, SE, SW, W, cell_color, cell_piece, get_deltas, in_promo_zone,
    is_farthest_rank, ray_table, sq_col, sq_row, step_sq,
};
use std::sync::OnceLock;

const HOOK_ORTHO_NS: [usize; 2] = [N, S];
const HOOK_ORTHO_EW: [usize; 2] = [E, W];
const HOOK_TURN_NE: [usize; 2] = [NW, SE];
const HOOK_TURN_SE: [usize; 2] = [NE, SW];
const HOOK_TURN_SW: [usize; 2] = [SE, NW];
const HOOK_TURN_NW: [usize; 2] = [NE, SW];

/// Compact key for effect-dedup: two moves from the same piece are duplicates
/// when they move to the same square with the same promotion flag, capture
/// the same piece, and capture the same mid piece on the same square. Sorting
/// the per-piece range by this key makes duplicates adjacent, so one linear
/// pass removes them with no hash table and no thread-local state.
#[inline]
fn effect_key(m: &Move) -> u64 {
    u64::from(m.from_sq)
        | (u64::from(m.to_sq) << 11)
        | (u64::from(m.promotion) << 22)
        | (u64::from(m.captured_piece) << 23)
        | (u64::from(m.mid_piece != 0) << 32)
        | ((u64::from(m.mid_sq) & 0xFFF) << 33)
}

/// Remove duplicate-effect moves appended in `moves[start..]`.
///
/// Every generator emits one piece's moves contiguously into the shared
/// buffer, so dedup only ever needs the range that piece just wrote. Sorting
/// that range by [`effect_key`] and compacting in place keeps the buffer (and
/// its allocation) owned by the caller — the search's pooled buffers flow
/// straight through, and no global or thread-local set is involved.
pub fn dedup_piece_range(moves: &mut Vec<Move>, start: usize) {
    let len = moves.len() - start;
    if len < 2 {
        return;
    }
    moves[start..].sort_unstable_by_key(effect_key);
    let mut write = start + 1;
    let mut prev = effect_key(&moves[start]);
    for read in start + 1..moves.len() {
        let key = effect_key(&moves[read]);
        if key != prev {
            prev = key;
            if write != read {
                moves[write] = moves[read];
            }
            write += 1;
        }
    }
    moves.truncate(write);
}

/// Push `m` without any dedup bookkeeping. Public so the fast template path
/// in attack.rs builds promotion variants with identical rules in both
/// generators; the per-piece `dedup_piece_range` pass removes duplicates after.
#[inline]
pub fn push_move_raw(moves: &mut Vec<Move>, m: Move) {
    moves.push(m);
}

// ── PRECOMPUTED JUMP DESTINATIONS ──────────────────────────────
/// Precomputed jump destinations: `[pt][sq][color]` → up to 8 target
/// squares per color (`INVALID_SQ` when unused).
type JumpTable = Box<[[[[u16; 8]; 2]; NUM_SQUARES]]>;
/// One piece type's jump table: [square][color] -> [target; 8].
type JumpEntry = [[[u16; 8]; 2]; NUM_SQUARES];

static JUMP_TABLE: OnceLock<JumpTable> = OnceLock::new();

fn jump_table() -> &'static [[[[u16; 8]; 2]; NUM_SQUARES]] {
    JUMP_TABLE.get_or_init(|| {
        // Heap-allocated directly (a fixed-size Box<[[[..];..];512]> would
        // materialize ~21 MB on the stack during construction). Building via
        // map/collect creates each entry on the stack one at a time.
        // `from_fn` builds each entry directly in the Vec's storage, avoiding
        // a ~41 KB stack temporary per element.
        let mut table: Vec<JumpEntry> = (0..512)
            .map(|_| std::array::from_fn(|_| [[INVALID_SQ; 8]; 2]))
            .collect();
        for pt in 1..=301u16 {
            let mv = pieces::movement(pt);
            if mv.jumps.is_empty() {
                continue;
            }
            for (sq, entries) in table[pt as usize].iter_mut().enumerate() {
                let r = sq_row(sq) as i32;
                let c = sq_col(sq) as i32;
                for (color, dests) in entries.iter_mut().enumerate() {
                    let mut next = [INVALID_SQ; 8];
                    for (j, &(jdr, jdc)) in mv.jumps.iter().enumerate() {
                        if j >= 8 {
                            break;
                        }
                        let (dr, dc) = if color == BLACK as usize {
                            (i32::from(jdr), i32::from(jdc))
                        } else {
                            (-i32::from(jdr), -i32::from(jdc))
                        };
                        let nr = r + dr;
                        let nc = c + dc;
                        if nr >= 0 && nr < BOARD_SIZE as i32 && nc >= 0 && nc < BOARD_SIZE as i32 {
                            next[j] = (nr as usize * BOARD_SIZE + nc as usize) as u16;
                        }
                    }
                    *dests = next;
                }
            }
        }
        table.into_boxed_slice()
    })
}

/// Generate pseudo-legal moves (fast, no legality filtering).
///
/// Uses the flat attack templates (attack.rs) for the ~90% of
/// pieces that are pure jumps/steps/slides/area/igui, avoiding heap-Vec
/// `Movement` reads. When a special piece (hook, range-capturer, lion
/// mid-capture) is present, falls back to the full `pieces::movement`
/// path. Reference: docx §5.3 — template generation scales with the
/// board perimeter.
pub fn generate_pseudo_legal_moves(board: &Board) -> Vec<Move> {
    let mut moves = Vec::with_capacity(512);
    generate_pseudo_legal_moves_into(&mut moves, board);
    moves
}

/// [`generate_pseudo_legal_moves`], but writing into a caller-owned buffer.
///
/// The search reuses one buffer per ply (see `search::buffers`), so this is
/// the allocation-free entry point used in the hot path: after the first few
/// nodes the buffer already has capacity and nothing is allocated at all.
pub fn generate_pseudo_legal_moves_into(moves: &mut Vec<Move>, board: &Board) {
    moves.clear();
    let color = board.side_to_move;
    let c = color as usize;
    let rt = ray_table();
    let jt = jump_table();
    let t = crate::attack::templates();

    for i in 0..board.piece_list_len[c] {
        let sq = board.piece_list[c][i] as usize;
        if sq == INVALID_SQ as usize {
            continue;
        }
        let cell = board.cells[sq];
        if cell == EMPTY_CELL {
            continue;
        }
        let pt = cell_piece(cell);
        let start = moves.len();
        let tmpl = &t[(pt as usize).min(511)][color as usize];

        // Fast path: pure jumps/steps/slides/area/igui.
        //
        // `fast_piece` can emit duplicate destinations when area steps overlap
        // with regular jumps (both are flattened into `tmpl.jumps`), so the
        // dedup pass is still required. With `Move: Copy` the compaction is a
        // plain word copy — no `.clone()` per element.
        if tmpl.valid {
            crate::attack::fast_piece(
                crate::attack::FastCtx {
                    board,
                    sq,
                    pt,
                    color,
                    tmpl,
                    rt,
                },
                moves,
            );
            dedup_piece_range(moves, start);
            continue;
        }

        // Fallback: special pieces need the original movement logic.
        let mv = pieces::movement(pt);

        gen_slides(
            SlideCtx {
                board,
                sq,
                pt,
                color,
                mv,
                rt,
            },
            moves,
        );
        gen_jumps_fast(
            JumpCtx {
                board,
                sq,
                pt,
                color,
                mv,
                jt,
            },
            moves,
        );

        if mv.hook.is_some() {
            gen_hooks(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.area > 0 {
            gen_area(
                AreaCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                },
                moves,
            );
        }
        if !mv.range_capture.is_empty() {
            gen_range_capture(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.igui {
            gen_igui(
                PieceCtx {
                    board,
                    sq,
                    pt,
                    color,
                },
                moves,
            );
        }
        dedup_piece_range(moves, start);
    }
}

/// Generate pseudo-legal quiet (non-capture) moves only into `moves`.
///
/// Used by the search's quiet stage (Stage 2 in pvs.rs) so it does not
/// regenerate captures already searched in Stage 1 (`generate_captures_bb_into`).
///
/// For `tmpl.valid` pieces (the ~90% that use the fast template path),
/// `fast_piece_quiets` emits each destination at most once, so no dedup pass
/// is needed. For special pieces we generate all moves then compact to quiets
/// only — special pieces are rare on the board so the cost is negligible.
pub fn generate_pseudo_legal_quiets_into(moves: &mut Vec<Move>, board: &Board) {
    moves.clear();
    let color = board.side_to_move;
    let c = color as usize;
    let rt = ray_table();
    let jt = jump_table();
    let t = crate::attack::templates();

    for i in 0..board.piece_list_len[c] {
        let sq = board.piece_list[c][i] as usize;
        if sq == INVALID_SQ as usize {
            continue;
        }
        let cell = board.cells[sq];
        if cell == EMPTY_CELL {
            continue;
        }
        let pt = cell_piece(cell);
        let start = moves.len();
        let tmpl = &t[(pt as usize).min(511)][color as usize];

        if tmpl.valid {
            crate::attack::fast_piece_quiets(
                crate::attack::FastCtx {
                    board,
                    sq,
                    pt,
                    color,
                    tmpl,
                    rt,
                },
                moves,
            );
            continue;
        }

        // Fallback: special pieces — generate all moves, then compact quiets.
        let mv = pieces::movement(pt);
        gen_slides(
            SlideCtx {
                board,
                sq,
                pt,
                color,
                mv,
                rt,
            },
            moves,
        );
        gen_jumps_fast(
            JumpCtx {
                board,
                sq,
                pt,
                color,
                mv,
                jt,
            },
            moves,
        );
        if mv.hook.is_some() {
            gen_hooks(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.area > 0 {
            gen_area(
                AreaCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                },
                moves,
            );
        }
        if !mv.range_capture.is_empty() {
            gen_range_capture(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.igui {
            gen_igui(
                PieceCtx {
                    board,
                    sq,
                    pt,
                    color,
                },
                moves,
            );
        }
        // Compact: keep only quiets (no landing/mid capture and no
        // intermediate range captures). A range-capture move that lands on an
        // empty square after flying over pieces has `caps_value != 0`; it is
        // tactical and is searched in Stage 1. A pure range move to an empty
        // square has `caps_value == 0` and must stay here: excluding every
        // `range_cap` move used to hide all non-capturing Great General /
        // Vice General / Flying General moves from the search.
        // `Move` is Copy so this is a plain word copy, no clone.
        let mut write = start;
        for read in start..moves.len() {
            let m = moves[read];
            if m.captured_piece == 0 && m.mid_piece == 0 && m.caps_value == 0 {
                if write != read {
                    moves[write] = m;
                }
                write += 1;
            }
        }
        moves.truncate(write);
    }
}

/// Generate legal moves.
///
/// Taikyoku Shogi has NO check (SPEC §7.3): a move is legal iff it follows
/// the piece's movement atoms. There is nothing to filter — the previous
/// version dropped any move that left the royals "in check", which is a
/// concept that does not exist in this variant and silently hid valid
/// moves, including winning royal captures.
pub fn generate_legal_moves(board: &Board) -> Vec<Move> {
    generate_pseudo_legal_moves(board)
}

/// Generate pseudo-legal capture/promotion moves only (fast), writing them
/// into a caller-owned buffer (the search's per-ply scratch, so the hot path
/// never allocates).
pub fn generate_pseudo_legal_captures_into(moves: &mut Vec<Move>, board: &Board) {
    moves.clear();
    let color = board.side_to_move;
    let c = color as usize;
    let rt = ray_table();
    let jt = jump_table();

    for i in 0..board.piece_list_len[c] {
        let sq = board.piece_list[c][i] as usize;
        if sq == INVALID_SQ as usize {
            continue;
        }
        let cell = board.cells[sq];
        if cell == EMPTY_CELL {
            continue;
        }
        let pt = cell_piece(cell);
        let start = moves.len();
        let mv = pieces::movement(pt);

        gen_slides_captures(
            SlideCtx {
                board,
                sq,
                pt,
                color,
                mv,
                rt,
            },
            moves,
        );
        gen_jumps_captures(
            JumpCtx {
                board,
                sq,
                pt,
                color,
                mv,
                jt,
            },
            moves,
        );

        if mv.hook.is_some() {
            gen_hooks_captures(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.area > 0 {
            gen_area_captures(
                AreaCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                },
                moves,
            );
        }
        if !mv.range_capture.is_empty() {
            gen_range_capture(
                SlideCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                },
                moves,
            );
        }
        if mv.igui {
            gen_igui(
                PieceCtx {
                    board,
                    sq,
                    pt,
                    color,
                },
                moves,
            );
        }
        dedup_piece_range(moves, start);
    }
}

// capture generators

#[derive(Clone, Copy)]
pub(crate) struct SlideCtx<'a> {
    pub board: &'a Board,
    pub sq: usize,
    pub pt: u16,
    pub color: u8,
    pub mv: &'a Movement,
    pub rt: &'a RayTable,
}

#[derive(Clone, Copy)]
struct JumpCtx<'a> {
    board: &'a Board,
    sq: usize,
    pt: u16,
    color: u8,
    mv: &'a Movement,
    jt: &'static [[[[u16; 8]; 2]; NUM_SQUARES]],
}

#[derive(Clone, Copy)]
struct AreaCtx<'a> {
    board: &'a Board,
    sq: usize,
    pt: u16,
    color: u8,
    mv: &'a Movement,
}

#[derive(Clone, Copy)]
struct PieceCtx<'a> {
    board: &'a Board,
    sq: usize,
    pt: u16,
    color: u8,
}
fn gen_slides_captures(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let rt = ctx.rt;
    for &(dir, max_range) in &mv.slides {
        let ray = rt.ray_for_color(sq, dir as usize, color);
        let limit = if max_range == 0 {
            ray.len()
        } else {
            (max_range as usize).min(ray.len())
        };

        for &rsq in ray.iter().take(limit) {
            let target_sq = rsq as usize;
            let target = board.cells[target_sq];
            if target == EMPTY_CELL {
                // Non-capturing promotion: only include if entering promo zone.
                if in_promo_zone(target_sq, color) && can_promote(pt) {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: target_sq as u16,
                            pt,
                            color,
                            target: EMPTY_CELL,
                        },
                    );
                }
            } else if cell_color(target) != color {
                add_move(
                    moves,
                    AddMoveCtx {
                        from: sq as u16,
                        to: target_sq as u16,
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
}

fn gen_jumps_captures(ctx: JumpCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let jt = ctx.jt;
    if mv.jumps.is_empty() {
        return;
    }
    let dests = &jt[pt as usize][sq][color as usize];
    for &nsq in dests.iter().take(mv.jumps.len().min(8)) {
        if nsq == INVALID_SQ {
            continue;
        }
        let nsq_u = nsq as usize;
        let target = board.cells[nsq_u];
        if target != EMPTY_CELL && cell_color(target) != color {
            add_move(
                moves,
                AddMoveCtx {
                    from: sq as u16,
                    to: nsq,
                    pt: pt,
                    color: color,
                    target: target,
                },
            );
        }
    }
}

fn gen_hooks_captures(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let rt = ctx.rt;
    let dirs: &[usize] = match mv.hook {
        Some(HookType::Orthogonal) => &[N, E, S, W],
        Some(HookType::Diagonal) => &[NE, SE, SW, NW],
        None => return,
    };

    for &d in dirs {
        let ray = rt.ray_for_color(sq, d, color);
        for &mid_sq in ray {
            let mid = mid_sq as usize;
            let target = board.cells[mid];
            if target != EMPTY_CELL {
                if cell_color(target) != color {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: mid_sq,
                            pt: pt,
                            color: color,
                            target: target,
                        },
                    );
                }
                break;
            }
            let turn_dirs: &[usize] = match mv.hook {
                Some(HookType::Orthogonal) => {
                    if d == N || d == S {
                        &HOOK_ORTHO_EW
                    } else {
                        &HOOK_ORTHO_NS
                    }
                }
                Some(HookType::Diagonal) => match d {
                    NE => &HOOK_TURN_NE,
                    SE => &HOOK_TURN_SE,
                    SW => &HOOK_TURN_SW,
                    NW => &HOOK_TURN_NW,
                    _ => &[],
                },
                None => &[],
            };
            for &td in turn_dirs {
                let turn_ray = rt.ray_for_color(mid, td, color);
                for &tsq in turn_ray {
                    let t = board.cells[tsq as usize];
                    if t == EMPTY_CELL {
                        continue;
                    }
                    if cell_color(t) != color {
                        add_move(
                            moves,
                            AddMoveCtx {
                                from: sq as u16,
                                to: tsq,
                                pt: pt,
                                color: color,
                                target: t,
                            },
                        );
                    }
                    break;
                }
            }
        }
    }
}

fn gen_area_captures(ctx: AreaCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let r = sq_row(sq) as i32;
    let c = sq_col(sq) as i32;

    for d1 in 0..NUM_DIRS {
        let (dr1, dc1) = get_deltas(d1, color);
        let r1 = r + dr1;
        let c1 = c + dc1;
        if r1 < 0 || r1 >= BOARD_SIZE as i32 || c1 < 0 || c1 >= BOARD_SIZE as i32 {
            continue;
        }
        let sq1 = r1 as usize * BOARD_SIZE + c1 as usize;
        let t1 = board.cells[sq1];
        if t1 != EMPTY_CELL && cell_color(t1) == color {
            continue;
        }

        if t1 != EMPTY_CELL && cell_color(t1) != color {
            add_move(
                moves,
                AddMoveCtx {
                    from: sq as u16,
                    to: sq1 as u16,
                    pt: pt,
                    color: color,
                    target: t1,
                },
            );
        }

        if mv.area >= 2 {
            for d2 in 0..NUM_DIRS {
                let (dr2, dc2) = get_deltas(d2, color);
                let r2 = r1 + dr2;
                let c2 = c1 + dc2;
                if r2 < 0 || r2 >= BOARD_SIZE as i32 || c2 < 0 || c2 >= BOARD_SIZE as i32 {
                    continue;
                }
                let sq2 = r2 as usize * BOARD_SIZE + c2 as usize;
                if sq2 == sq {
                    continue;
                }
                let t2 = board.cells[sq2];
                if t2 != EMPTY_CELL && cell_color(t2) == color {
                    continue;
                }

                if t1 != EMPTY_CELL && cell_color(t1) != color {
                    let mut m = Move::simple(sq as u16, sq2 as u16);
                    m.mid_sq = sq1 as u16;
                    m.mid_piece = cell_piece(t1);
                    m.mid_color = cell_color(t1);
                    if t2 != EMPTY_CELL {
                        m.captured_piece = cell_piece(t2);
                        m.captured_color = cell_color(t2);
                    }
                    moves.push(m);
                } else if t2 != EMPTY_CELL && cell_color(t2) != color {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: sq2 as u16,
                            pt,
                            color,
                            target: t2,
                        },
                    );
                }
            }
        }
    }
}

#[inline]
fn can_promote(pt: u16) -> bool {
    pieces::promotes_to(pt).is_some()
}

#[derive(Clone, Copy)]
pub struct AddMoveCtx {
    pub from: u16,
    pub to: u16,
    pub pt: u16,
    pub color: u8,
    pub target: Cell,
}

/// Add a move with promotion-variant handling (public: the fast template
/// path in attack.rs delegates here so promotion rules are identical in
/// both generators).
/// Build a plain (non-igui, non-range) move to `to`, optionally promoting.
fn simple_move(from: u16, to: u16, promotion: bool, captured: u16, cap_color: u8) -> Move {
    Move {
        from_sq: from,
        to_sq: to,
        promotion,
        captured_piece: captured,
        captured_color: cap_color,
        is_igui: false,
        mid_sq: INVALID_SQ,
        mid_piece: 0,
        mid_color: 0,
        range_cap: false,
        caps_value: 0,
    }
}

pub fn add_move(moves: &mut Vec<Move>, ctx: AddMoveCtx) {
    let from = ctx.from;
    let to = ctx.to;
    let pt = ctx.pt;
    let color = ctx.color;
    let target = ctx.target;
    let (captured, cap_color) = if target == EMPTY_CELL {
        (0, 0)
    } else {
        (cell_piece(target), cell_color(target))
    };

    if !can_promote(pt) {
        push_move_raw(moves, simple_move(from, to, false, captured, cap_color));
        return;
    }

    let from_in_zone = in_promo_zone(from as usize, color);
    let to_in_zone = in_promo_zone(to as usize, color);
    let is_capture = captured != 0;
    let may_promote = to_in_zone && (!from_in_zone || is_capture);
    let must_promote =
        to_in_zone && is_farthest_rank(to as usize, color) && pieces::must_promote_at_far_rank(pt);

    if must_promote {
        push_move_raw(moves, simple_move(from, to, true, captured, cap_color));
    } else if may_promote {
        push_move_raw(moves, simple_move(from, to, false, captured, cap_color));
        push_move_raw(moves, simple_move(from, to, true, captured, cap_color));
    } else {
        push_move_raw(moves, simple_move(from, to, false, captured, cap_color));
    }
}

fn gen_slides(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let rt = ctx.rt;
    for &(dir, max_range) in &mv.slides {
        let ray = rt.ray_for_color(sq, dir as usize, color);
        let limit = if max_range == 0 {
            ray.len()
        } else {
            (max_range as usize).min(ray.len())
        };

        for &rsq in ray.iter().take(limit) {
            let target_sq = rsq as usize;
            let target = board.cells[target_sq];
            if target == EMPTY_CELL {
                add_move(
                    moves,
                    AddMoveCtx {
                        from: sq as u16,
                        to: target_sq as u16,
                        pt,
                        color,
                        target: EMPTY_CELL,
                    },
                );
            } else if cell_color(target) != color {
                add_move(
                    moves,
                    AddMoveCtx {
                        from: sq as u16,
                        to: target_sq as u16,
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
}

/// Fast jump generation using precomputed destination table.
fn gen_jumps_fast(ctx: JumpCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let jt = ctx.jt;
    if mv.jumps.is_empty() {
        return;
    }
    let dests = &jt[pt as usize][sq][color as usize];
    for &nsq in dests.iter().take(mv.jumps.len().min(8)) {
        if nsq == INVALID_SQ {
            continue;
        }
        let nsq_u = nsq as usize;
        let target = board.cells[nsq_u];
        if target == EMPTY_CELL {
            add_move(
                moves,
                AddMoveCtx {
                    from: sq as u16,
                    to: nsq,
                    pt: pt,
                    color: color,
                    target: EMPTY_CELL,
                },
            );
        } else if cell_color(target) != color {
            add_move(
                moves,
                AddMoveCtx {
                    from: sq as u16,
                    to: nsq,
                    pt: pt,
                    color: color,
                    target: target,
                },
            );
        }
    }
}

fn gen_hooks(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let rt = ctx.rt;
    let dirs: &[usize] = match mv.hook {
        Some(HookType::Orthogonal) => &[N, E, S, W],
        Some(HookType::Diagonal) => &[NE, SE, SW, NW],
        None => return,
    };

    for &d in dirs {
        let ray = rt.ray_for_color(sq, d, color);
        for &mid_sq in ray {
            let mid = mid_sq as usize;
            let target = board.cells[mid];
            if target != EMPTY_CELL {
                if cell_color(target) != color {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: mid_sq,
                            pt: pt,
                            color: color,
                            target: target,
                        },
                    );
                }
                break;
            }
            let turn_dirs: &[usize] = match mv.hook {
                Some(HookType::Orthogonal) => {
                    if d == N || d == S {
                        &HOOK_ORTHO_EW
                    } else {
                        &HOOK_ORTHO_NS
                    }
                }
                Some(HookType::Diagonal) => match d {
                    NE => &HOOK_TURN_NE,
                    SE => &HOOK_TURN_SE,
                    SW => &HOOK_TURN_SW,
                    NW => &HOOK_TURN_NW,
                    _ => &[],
                },
                None => &[],
            };
            for &td in turn_dirs {
                let turn_ray = rt.ray_for_color(mid, td, color);
                for &tsq in turn_ray {
                    let t = board.cells[tsq as usize];
                    if t == EMPTY_CELL {
                        add_move(
                            moves,
                            AddMoveCtx {
                                from: sq as u16,
                                to: tsq,
                                pt: pt,
                                color: color,
                                target: EMPTY_CELL,
                            },
                        );
                    } else if cell_color(t) != color {
                        add_move(
                            moves,
                            AddMoveCtx {
                                from: sq as u16,
                                to: tsq,
                                pt: pt,
                                color: color,
                                target: t,
                            },
                        );
                        break;
                    } else {
                        break;
                    }
                }
            }
        }
    }
}

fn gen_area(ctx: AreaCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let r = sq_row(sq) as i32;
    let c = sq_col(sq) as i32;

    for d1 in 0..NUM_DIRS {
        let (dr1, dc1) = get_deltas(d1, color);
        let r1 = r + dr1;
        let c1 = c + dc1;
        if r1 < 0 || r1 >= BOARD_SIZE as i32 || c1 < 0 || c1 >= BOARD_SIZE as i32 {
            continue;
        }
        let sq1 = r1 as usize * BOARD_SIZE + c1 as usize;
        let t1 = board.cells[sq1];
        if t1 != EMPTY_CELL && cell_color(t1) == color {
            continue;
        }

        add_move(
            moves,
            AddMoveCtx {
                from: sq as u16,
                to: sq1 as u16,
                pt: pt,
                color: color,
                target: t1,
            },
        );

        if mv.area >= 2 {
            for d2 in 0..NUM_DIRS {
                let (dr2, dc2) = get_deltas(d2, color);
                let r2 = r1 + dr2;
                let c2 = c1 + dc2;
                if r2 < 0 || r2 >= BOARD_SIZE as i32 || c2 < 0 || c2 >= BOARD_SIZE as i32 {
                    continue;
                }
                let sq2 = r2 as usize * BOARD_SIZE + c2 as usize;
                if sq2 == sq {
                    continue;
                }
                let t2 = board.cells[sq2];
                if t2 != EMPTY_CELL && cell_color(t2) == color {
                    continue;
                }

                if t1 != EMPTY_CELL && cell_color(t1) != color {
                    let mut m = Move::simple(sq as u16, sq2 as u16);
                    m.mid_sq = sq1 as u16;
                    m.mid_piece = cell_piece(t1);
                    m.mid_color = cell_color(t1);
                    if t2 != EMPTY_CELL {
                        m.captured_piece = cell_piece(t2);
                        m.captured_color = cell_color(t2);
                    }
                    push_move_raw(moves, m);
                } else {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: sq2 as u16,
                            pt,
                            color,
                            target: t2,
                        },
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct RangeVariant {
    from: u16,
    to: u16,
    captured: u16,
    cap_color: u8,
    caps_value: i32,
    promotion: bool,
}

/// Append one range-capture move variant with the given promotion flag.
fn push_range_variant(moves: &mut Vec<Move>, v: RangeVariant) {
    let mut m = Move::simple(v.from, v.to);
    m.promotion = v.promotion;
    m.captured_piece = v.captured;
    m.captured_color = v.cap_color;
    m.range_cap = true;
    m.caps_value = v.caps_value;
    moves.push(m);
}

/// Append every legal landing variant for one range-capture destination.
///
/// Promotion follows [`RULES.md`](docs/RULES.md): a piece may promote when it
/// moves into the zone from outside, or when it captures an **opponent's**
/// piece while inside the zone. Range captures may jump over and capture
/// friendly pieces too, so `captures_enemy` is tracked separately: sweeping
/// over one's own pieces while inside the zone does not qualify. The old code
/// only considered promotion when the landing square held a piece, silently
/// dropping the promoted variants of empty-square sweeps.
#[derive(Clone, Copy)]
struct RangeMoveCtx {
    from: usize,
    to: usize,
    pt: u16,
    color: u8,
    target: Cell,
    caps_value: i32,
    from_in_zone: bool,
    captures_enemy: bool,
}

fn push_range_capture_move(moves: &mut Vec<Move>, ctx: RangeMoveCtx) {
    let from = ctx.from;
    let to = ctx.to;
    let pt = ctx.pt;
    let color = ctx.color;
    let target = ctx.target;
    let caps_value = ctx.caps_value;
    let from_in_zone = ctx.from_in_zone;
    let captures_enemy = ctx.captures_enemy;
    let (captured, cap_color) = if target == EMPTY_CELL {
        (0, 0)
    } else {
        (cell_piece(target), cell_color(target))
    };
    let to_in_zone = in_promo_zone(to, color);
    let enters_zone = !from_in_zone && to_in_zone;
    let may_promo =
        can_promote(pt) && to_in_zone && (enters_zone || (from_in_zone && captures_enemy));
    // Mirror `add_move`: forced promotion on the farthest rank is independent
    // of the optional-promotion condition, so both generators agree.
    let must_promo =
        to_in_zone && is_farthest_rank(to, color) && pieces::must_promote_at_far_rank(pt);

    let base = RangeVariant {
        from: from as u16,
        to: to as u16,
        captured,
        cap_color,
        caps_value,
        promotion: false,
    };
    if must_promo {
        push_range_variant(
            moves,
            RangeVariant {
                promotion: true,
                ..base
            },
        );
    } else if may_promo {
        push_range_variant(moves, base);
        push_range_variant(
            moves,
            RangeVariant {
                promotion: true,
                ..base
            },
        );
    } else {
        push_range_variant(moves, base);
    }
}

pub(crate) fn gen_range_capture(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let mv = ctx.mv;
    let rt = ctx.rt;
    let piece_rank = pieces::rank(pt);
    let from_in_zone = in_promo_zone(sq, color);

    for &dir in &mv.range_capture {
        let ray = rt.ray_for_color(sq, dir as usize, color);
        // Running sum of values captured on intermediate squares. Every
        // emitted move captures ALL occupied squares between `from` and its
        // destination (recomputed incrementally in apply_move), so the sum
        // only grows along the ray. `captures_enemy` is tracked separately
        // because promotion inside the zone requires an opponent capture;
        // friendly pieces may also be swept up by a range capture.
        let mut caps_value: i32 = 0;
        let mut captures_enemy = false;

        for &rsq in ray {
            let target = board.cells[rsq as usize];
            if target == EMPTY_CELL {
                push_range_capture_move(
                    moves,
                    RangeMoveCtx {
                        from: sq,
                        to: rsq as usize,
                        pt,
                        color,
                        target: EMPTY_CELL,
                        caps_value,
                        from_in_zone,
                        captures_enemy,
                    },
                );
            } else {
                let t_pt = cell_piece(target);
                let t_rank = pieces::rank(t_pt);
                if t_rank > piece_rank {
                    // The move that stops at `rsq` captures it as the landing
                    // square; for later destinations along this ray it becomes
                    // an intermediate capture and its value joins `caps_value`.
                    let target_is_enemy = cell_color(target) != color;
                    push_range_capture_move(
                        moves,
                        RangeMoveCtx {
                            from: sq,
                            to: rsq as usize,
                            pt,
                            color,
                            target,
                            caps_value,
                            from_in_zone,
                            captures_enemy: captures_enemy || target_is_enemy,
                        },
                    );
                    caps_value += pieces::value(t_pt);
                    captures_enemy |= target_is_enemy;
                } else {
                    break;
                }
            }
        }
    }
}

fn gen_igui(ctx: PieceCtx<'_>, moves: &mut Vec<Move>) {
    let board = ctx.board;
    let sq = ctx.sq;
    let pt = ctx.pt;
    let color = ctx.color;
    for d in 0..NUM_DIRS {
        if let Some(nsq) = step_sq(sq, d, color) {
            let target = board.cells[nsq];
            if target != EMPTY_CELL && cell_color(target) != color {
                add_igui_move(
                    moves,
                    IguiCtx {
                        sq,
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

#[derive(Clone, Copy)]
pub struct IguiCtx {
    pub sq: usize,
    pub victim_sq: usize,
    pub pt: u16,
    pub color: u8,
    pub target: Cell,
}

/// Build an igui (stationary capture) move. The mover stays on `sq`; the
/// victim sits on `victim_sq`, which is stored in `mid_sq` so that
/// `Board::apply_move` / `undo_move` can remove and restore it.
pub fn add_igui_move(moves: &mut Vec<Move>, ctx: IguiCtx) {
    let sq = ctx.sq;
    let victim_sq = ctx.victim_sq;
    let pt = ctx.pt;
    let color = ctx.color;
    let target = ctx.target;
    let in_zone = in_promo_zone(sq, color);
    let may_promo = can_promote(pt) && in_zone;
    let captured = cell_piece(target);
    let cap_color = cell_color(target);
    let base = |promo: bool| Move {
        from_sq: sq as u16,
        to_sq: sq as u16,
        promotion: promo,
        captured_piece: captured,
        captured_color: cap_color,
        is_igui: true,
        mid_sq: victim_sq as u16,
        mid_piece: 0,
        mid_color: 0,
        range_cap: false,
        caps_value: 0,
    };
    if may_promo {
        push_move_raw(moves, base(false));
        push_move_raw(moves, base(true));
    } else {
        push_move_raw(moves, base(false));
    }
}
