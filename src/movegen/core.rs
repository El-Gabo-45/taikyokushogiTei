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
use std::cell::RefCell;
use std::sync::OnceLock;

const HOOK_ORTHO_NS: [usize; 2] = [N, S];
const HOOK_ORTHO_EW: [usize; 2] = [E, W];
const HOOK_TURN_NE: [usize; 2] = [NW, SE];
const HOOK_TURN_SE: [usize; 2] = [NE, SW];
const HOOK_TURN_SW: [usize; 2] = [SE, NW];
const HOOK_TURN_NW: [usize; 2] = [NE, SW];

/// Compact key for effect-dedup: two moves from the same piece are duplicates
/// when they move to the same square with the same promotion flag, capture
/// the same piece, and capture the same mid piece on the same square.
#[inline]
fn effect_key(m: &Move) -> u64 {
    u64::from(m.from_sq)
        | (u64::from(m.to_sq) << 11)
        | (u64::from(m.promotion) << 22)
        | (u64::from(m.captured_piece) << 23)
        | (u64::from(m.mid_piece != 0) << 32)
        | ((u64::from(m.mid_sq) & 0xFFF) << 33)
}

/// Reusable per-thread open-addressing table for [`dedup_piece_range`].
///
/// `slots[i].1` is the generation stamp that wrote the slot: a slot whose
/// stamp is not the current one is empty. Incrementing the stamp instead of
/// clearing the table keeps the common case allocation-free and O(1) per
/// move, which matters because the old sort-and-compact pass was ~15 % of all
/// retired instructions in a depth-2 profile (the rollback-capable pieces
/// emit large move ranges).
struct DedupScratch {
    slots: Vec<(u64, u32)>,
    stamp: u32,
}

impl DedupScratch {
    /// Start a new dedup call with room for `len` keys at a ≤50 % load factor.
    fn begin(&mut self, len: usize) {
        let needed = (len * 2).next_power_of_two().max(64);
        if self.slots.len() < needed {
            // Stale entries keep their old stamps, so the resize does not
            // need to clear anything.
            self.slots.resize(needed, (0, 0));
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            // A full 32-bit wrap: every slot's stamp could collide with the
            // new one, so reset once every ~4 billion calls.
            self.slots.fill((0, 0));
            self.stamp = 1;
        }
    }

    /// Insert `key`; returns `false` when it was already present.
    #[inline]
    fn insert(&mut self, key: u64) -> bool {
        let mask = self.slots.len() - 1;
        let stamp = self.stamp;
        // Multiplication by an odd constant spreads the packed key (square,
        // promotion and capture fields) across the whole table; the low bits
        // are ignored because the table size is a power of two.
        let mut idx = ((key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize) & mask;
        loop {
            let (slot_key, slot_stamp) = self.slots[idx];
            if slot_stamp != stamp {
                self.slots[idx] = (key, stamp);
                return true;
            }
            if slot_key == key {
                return false;
            }
            idx = (idx + 1) & mask;
        }
    }
}

thread_local! {
    static DEDUP_SCRATCH: RefCell<DedupScratch> =
        const { RefCell::new(DedupScratch { slots: Vec::new(), stamp: 0 }) };
}

/// Remove duplicate-effect moves appended in `moves[start..]`.
///
/// Every generator emits one piece's moves contiguously into the shared
/// buffer, so dedup only ever needs the range that piece just wrote. A
/// linear-time hash pass preserves the first occurrence of each effect and
/// compacts in place, keeping the buffer (and its allocation) owned by the
/// caller — the search's pooled buffers flow straight through.
pub fn dedup_piece_range(moves: &mut Vec<Move>, start: usize) {
    let len = moves.len() - start;
    if len < 2 {
        return;
    }
    DEDUP_SCRATCH.with_borrow_mut(|scratch| {
        scratch.begin(len);
        let mut write = start;
        for read in start..moves.len() {
            let m = moves[read];
            if scratch.insert(effect_key(&m)) {
                if write != read {
                    moves[write] = m;
                }
                write += 1;
            }
        }
        moves.truncate(write);
    });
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
/// Resolved jump-destination table (`[pt] -> [sq][color] -> [dest; 8]`),
/// stored as a boxed slice. Public within the crate so hot callers can
/// resolve the `OnceLock` once and pass the reference down.
pub(crate) type JumpDestTable = [[[u16; 8]; 2]; NUM_SQUARES];

static JUMP_TABLE: OnceLock<JumpTable> = OnceLock::new();

pub(crate) fn jump_table() -> &'static [JumpDestTable] {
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
    let (rt, jt, t) = (ray_table(), jump_table(), crate::attack::templates());
    for &sq16 in crate::attack::moving_piece_list(board, color) {
        let sq = sq16 as usize;
        // Compact-list invariant: `piece_list_len` excludes the `INVALID_SQ`
        // tail left by swap-remove and every live entry names a non-empty
        // cell. These defensive skips ran once per piece on every node; they
        // are now assertions and the template table is indexed directly.
        debug_assert_ne!(sq, INVALID_SQ as usize);
        let cell = crate::attack::cell_at(board, sq);
        debug_assert_ne!(cell, EMPTY_CELL);
        let (pt, start) = (cell_piece(cell), moves.len());
        debug_assert!((pt as usize) < 512);
        let tmpl = crate::attack::template_for(t, pt, color);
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
        } else {
            let mv = pieces::movement(pt);
            gen_special::<MODE_ALL>(
                GenCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                    jt,
                },
                moves,
            );
        }
        if !tmpl.valid || tmpl.needs_dedup {
            dedup_piece_range(moves, start);
        }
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
    let (rt, jt, t) = (ray_table(), jump_table(), crate::attack::templates());
    for &sq16 in crate::attack::moving_piece_list(board, color) {
        let sq = sq16 as usize;
        // Compact-list invariant: `piece_list_len` excludes the `INVALID_SQ`
        // tail left by swap-remove and every live entry names a non-empty
        // cell. These defensive skips ran once per piece on every node; they
        // are now assertions and the template table is indexed directly.
        debug_assert_ne!(sq, INVALID_SQ as usize);
        let cell = crate::attack::cell_at(board, sq);
        debug_assert_ne!(cell, EMPTY_CELL);
        let (pt, start) = (cell_piece(cell), moves.len());
        debug_assert!((pt as usize) < 512);
        let tmpl = crate::attack::template_for(t, pt, color);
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
        } else {
            let mv = pieces::movement(pt);
            gen_special_quiets(
                GenCtx {
                    board,
                    sq,
                    pt,
                    color,
                    mv,
                    rt,
                    jt,
                },
                moves,
            );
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
        if !tmpl.valid || tmpl.needs_dedup {
            dedup_piece_range(moves, start);
        }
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

// Capture-only generation lives in `attack.rs` (`generate_captures_bb_into`),
// which emits tactical moves directly instead of generating and filtering the
// full move list.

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
    jt: &'a [JumpDestTable],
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

#[derive(Clone, Copy)]
struct GenCtx<'a> {
    board: &'a Board,
    sq: usize,
    pt: u16,
    color: u8,
    mv: &'a Movement,
    rt: &'a RayTable,
    jt: &'a [JumpDestTable],
}

fn gen_special<const MODE: u8>(ctx: GenCtx<'_>, moves: &mut Vec<Move>) {
    let GenCtx {
        board,
        sq,
        pt,
        color,
        mv,
        rt,
        jt,
    } = ctx;
    let s = SlideCtx {
        board,
        sq,
        pt,
        color,
        mv,
        rt,
    };
    gen_slides(s, moves);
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
        gen_hooks(s, moves);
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
        gen_range_capture::<MODE>(s, moves);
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
}

/// Generate the full move list for a "special" piece (hooks / range capture /
/// lion area) into `moves`. The search's capture stage calls this and keeps
/// only the tactical entries: it builds the range sweeps directly in
/// captures-only mode, and guarantees their ordinary slide/jump captures are
/// not lost.
pub(crate) fn gen_special_into(
    moves: &mut Vec<Move>,
    board: &Board,
    sq: usize,
    pt: u16,
    color: u8,
    mv: &Movement,
    rt: &RayTable,
    jt: &[JumpDestTable],
) {
    gen_special::<MODE_CAPTURES>(
        GenCtx {
            board,
            sq,
            pt,
            color,
            mv,
            rt,
            jt,
        },
        moves,
    );
}

fn gen_special_quiets(ctx: GenCtx<'_>, moves: &mut Vec<Move>) {
    let GenCtx {
        board,
        sq,
        pt,
        color,
        mv,
        rt,
        jt,
    } = ctx;
    let s = SlideCtx {
        board,
        sq,
        pt,
        color,
        mv,
        rt,
    };
    gen_slides(s, moves);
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
        gen_hooks(s, moves);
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
        gen_range_capture::<MODE_QUIETS>(s, moves);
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
}
#[inline]
fn can_promote(pt: u16) -> bool {
    pieces::can_promote(pt)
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
    let (board, sq, pt, color, mv, rt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.mv, ctx.rt);
    for &(dir, max_range) in &mv.slides {
        let ray = rt.ray_for_color(sq, dir as usize, color);
        let limit = if max_range == 0 {
            ray.len()
        } else {
            (max_range as usize).min(ray.len())
        };

        for &rsq in &ray[..limit] {
            let target_sq = rsq as usize;
            let target = crate::attack::cell_at(board, target_sq);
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
    let (board, sq, pt, color, mv, jt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.mv, ctx.jt);
    if mv.jumps.is_empty() {
        return;
    }
    let dests = &jt[pt as usize][sq][color as usize];
    for &nsq in &dests[..mv.jumps.len().min(8)] {
        if nsq == INVALID_SQ {
            continue;
        }
        let nsq_u = nsq as usize;
        let target = crate::attack::cell_at(board, nsq_u);
        if target == EMPTY_CELL {
            add_move(
                moves,
                AddMoveCtx {
                    from: sq as u16,
                    to: nsq,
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
                    to: nsq,
                    pt,
                    color,
                    target,
                },
            );
        }
    }
}

fn hook_turn_dirs(mv: &Movement, d: usize) -> &'static [usize] {
    match mv.hook {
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
    }
}
fn gen_hooks(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let (board, sq, pt, color, mv, rt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.mv, ctx.rt);
    let dirs: &[usize] = match mv.hook {
        Some(HookType::Orthogonal) => &[N, E, S, W],
        Some(HookType::Diagonal) => &[NE, SE, SW, NW],
        None => return,
    };
    for &d in dirs {
        for &mid_sq in rt.ray_for_color(sq, d, color) {
            let mid = mid_sq as usize;
            let target = crate::attack::cell_at(board, mid);
            if target != EMPTY_CELL {
                if cell_color(target) != color {
                    add_move(
                        moves,
                        AddMoveCtx {
                            from: sq as u16,
                            to: mid_sq,
                            pt,
                            color,
                            target,
                        },
                    );
                }
                break;
            }
            for &td in hook_turn_dirs(mv, d) {
                for &tsq in rt.ray_for_color(mid, td, color) {
                    let t = crate::attack::cell_at(board, tsq as usize);
                    if t == EMPTY_CELL {
                        add_move(
                            moves,
                            AddMoveCtx {
                                from: sq as u16,
                                to: tsq,
                                pt,
                                color,
                                target: EMPTY_CELL,
                            },
                        );
                    } else {
                        if cell_color(t) != color {
                            add_move(
                                moves,
                                AddMoveCtx {
                                    from: sq as u16,
                                    to: tsq,
                                    pt,
                                    color,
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
}

fn gen_area(ctx: AreaCtx<'_>, moves: &mut Vec<Move>) {
    let (board, sq, pt, color, mv) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.mv);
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
        let t1 = crate::attack::cell_at(board, sq1);
        if t1 != EMPTY_CELL && cell_color(t1) == color {
            continue;
        }

        add_move(
            moves,
            AddMoveCtx {
                from: sq as u16,
                to: sq1 as u16,
                pt,
                color,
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
                let t2 = crate::attack::cell_at(board, sq2);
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
#[inline]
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
    color: u8,
    target: Cell,
    caps_value: i32,
    from_in_zone: bool,
    captures_enemy: bool,
}

/// `can_promo_piece` and `must_promo_far_piece` are piece-type constants that
/// the caller resolves once per piece: both lookups go through the piece store
/// (`promotes_to`, forced-promotion set) and were previously repeated for every
/// square on every range-capture ray.
#[inline]
fn push_range_capture_move(
    moves: &mut Vec<Move>,
    ctx: RangeMoveCtx,
    can_promo_piece: bool,
    must_promo_far_piece: bool,
) {
    let from = ctx.from;
    let to = ctx.to;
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
        can_promo_piece && to_in_zone && (enters_zone || (from_in_zone && captures_enemy));
    // Mirror `add_move`: forced promotion on the farthest rank is independent
    // of the optional-promotion condition, so both generators agree.
    let must_promo = must_promo_far_piece && to_in_zone && is_farthest_rank(to, color);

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

/// Which range-capture moves a caller actually needs.
///
/// Range sweeps emit one move per reachable landing square. The search's
/// capture and quiet stages only keep a disjoint subset of them:
///
/// * [`MODE_ALL`] — both, for the full legal move generator.
/// * [`MODE_CAPTURES`] — landings that capture something (`target != EMPTY`
///   or swept `caps_value != 0`); pure empty-sweeps are skipped.
/// * [`MODE_QUIETS`] — only pure empty-sweeps (`target == EMPTY &&
///   caps_value == 0`), the exact complement.
///
/// The combined capture + quiet sets are unchanged; this only avoids building
/// moves the stage would immediately discard.
///
/// The mode is a const generic rather than a runtime argument on purpose: the
/// loop below revisits every square of every range-capture ray (~200 per
/// call), and a runtime `match` there would re-run the dispatch for each
/// square. With a const parameter the compiler emits one specialised loop per
/// mode and the dispatch disappears entirely.
const MODE_ALL: u8 = 0;
const MODE_CAPTURES: u8 = 1;
const MODE_QUIETS: u8 = 2;

fn gen_range_capture<const MODE: u8>(ctx: SlideCtx<'_>, moves: &mut Vec<Move>) {
    let (board, sq, pt, color, mv, rt) = (ctx.board, ctx.sq, ctx.pt, ctx.color, ctx.mv, ctx.rt);
    let piece_rank = pieces::rank(pt);
    let from_in_zone = in_promo_zone(sq, color);
    let can_promo_piece = can_promote(pt);
    let must_promo_far_piece = pieces::must_promote_at_far_rank(pt);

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
            let target = crate::attack::cell_at(board, rsq as usize);
            if target == EMPTY_CELL {
                // Pure empty sweep: a quiet move. Only emit it in the stages
                // that keep quiets; a sweep that already captured something
                // (`caps_value != 0`) is tactical instead.
                let wanted = if MODE == MODE_ALL {
                    true
                } else if MODE == MODE_CAPTURES {
                    caps_value != 0
                } else {
                    caps_value == 0
                };
                if !wanted {
                    continue;
                }
                push_range_capture_move(
                    moves,
                    RangeMoveCtx {
                        from: sq,
                        to: rsq as usize,
                        color,
                        target: EMPTY_CELL,
                        caps_value,
                        from_in_zone,
                        captures_enemy,
                    },
                    can_promo_piece,
                    must_promo_far_piece,
                );
            } else {
                let t_pt = cell_piece(target);
                let t_rank = pieces::rank(t_pt);
                if t_rank > piece_rank {
                    // The move that stops at `rsq` captures it as the landing
                    // square; for later destinations along this ray it becomes
                    // an intermediate capture and its value joins `caps_value`.
                    let target_is_enemy = cell_color(target) != color;
                    if MODE != MODE_QUIETS {
                        push_range_capture_move(
                            moves,
                            RangeMoveCtx {
                                from: sq,
                                to: rsq as usize,
                                color,
                                target,
                                caps_value,
                                from_in_zone,
                                captures_enemy: captures_enemy || target_is_enemy,
                            },
                            can_promo_piece,
                            must_promo_far_piece,
                        );
                    }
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
    let (board, sq, pt, color) = (ctx.board, ctx.sq, ctx.pt, ctx.color);
    for d in 0..NUM_DIRS {
        if let Some(nsq) = step_sq(sq, d, color) {
            let target = crate::attack::cell_at(board, nsq);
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

#[cfg(test)]
mod dedup_tests {
    use super::{Move, dedup_piece_range, effect_key};

    /// The previous sort-and-compact implementation, kept as the reference.
    fn sort_dedup(moves: &mut Vec<Move>, start: usize) {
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

    #[test]
    fn hash_dedup_matches_sort_dedup() {
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for round in 0..500usize {
            let prefix = round % 7;
            let n = (next() % 200) as usize;
            let mut original = Vec::with_capacity(prefix + n);
            for i in 0..prefix {
                original.push(Move::simple(i as u16, (i as u16) * 3));
            }
            for _ in 0..n {
                let mut m = Move::simple((next() % 40) as u16, (next() % 1296) as u16);
                m.promotion = next() & 1 == 0;
                m.captured_piece = (next() % 5) as u16;
                if next() % 3 == 0 {
                    m.mid_piece = (next() % 5) as u16;
                    m.mid_sq = (next() % 1296) as u16;
                }
                m.range_cap = next() % 4 == 0;
                m.caps_value = (next() % 9) as i32;
                original.push(m);
            }
            let mut sorted = original.clone();
            let mut hashed = original.clone();
            sort_dedup(&mut sorted, prefix);
            dedup_piece_range(&mut hashed, prefix);

            let mut sorted_keys: Vec<u64> = sorted[prefix..].iter().map(effect_key).collect();
            let mut hashed_keys: Vec<u64> = hashed[prefix..].iter().map(effect_key).collect();
            sorted_keys.sort_unstable();
            hashed_keys.sort_unstable();
            assert_eq!(sorted_keys, hashed_keys, "round {round}");
            let mut unique = hashed_keys.clone();
            unique.dedup();
            assert_eq!(
                unique.len(),
                hashed_keys.len(),
                "round {round}: duplicates left"
            );
            assert_eq!(&hashed[..prefix], &original[..prefix], "prefix disturbed");
        }
    }
}
