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

use crate::bitboard::Bitboard1296;
use crate::eval::psqt::{self, PsqtTable};
use crate::pieces;
use crate::types::{
    BLACK, BOARD_SIZE, Cell, DRAW_PLIES, EMPTY_CELL, GameResult, INVALID_SQ, MAX_PIECES_PER_SIDE,
    MAX_ROYALS, Move, NUM_SQUARES, UndoInfo, WHITE, ZobristTable, cell_color, cell_piece,
    make_cell, sq_index, zobrist_piece_key, zobrist_side_key, zobrist_table,
};
use std::fmt::Write;

/// Open-addressing `hash → occurrence-count` map, kept as the reference model
/// for repetition tests.
///
/// Production code does not use it any more: `record_repetition` scans the
/// live search path (bounded by `no_progress_plies`) instead, which avoids a
/// random table probe on every apply *and* undo. This type stays compiled
/// under `cfg(test)` so its unit tests keep pinning the exact semantics the
/// old implementation had, and so a randomized board-level test can compare
/// the path scan against a straightforward count.
#[cfg(test)]
#[derive(Clone, Default)]
struct RepetitionMap {
    slots: Vec<RepSlot>,
    occupied: usize,
}

#[cfg(test)]
#[derive(Clone, Copy, Default)]
struct RepSlot {
    key: u64,
    count: u32,
}

#[cfg(test)]
#[allow(dead_code)] // `clear` is only exercised indirectly by the board tests.
impl RepetitionMap {
    /// Replace the table with `cap` empty slots and reinsert every live entry.
    fn grow_to(&mut self, cap: usize) {
        let mut new_slots = vec![RepSlot::default(); cap];
        let mask = cap - 1;
        for old in &self.slots {
            if old.count == 0 {
                continue;
            }
            let mut idx = (old.key as usize) & mask;
            while new_slots[idx].count != 0 {
                idx = (idx + 1) & mask;
            }
            new_slots[idx] = *old;
        }
        self.slots = new_slots;
    }

    /// Number of times `key` has been recorded (0 when absent).
    /// Only tests query the map directly now; the hot path restores the
    /// parent count from `UndoInfo`.
    #[cfg(test)]
    #[inline]
    fn get(&self, key: u64) -> u32 {
        if self.slots.is_empty() {
            return 0;
        }
        let mask = self.slots.len() - 1;
        let mut idx = (key as usize) & mask;
        loop {
            let slot = self.slots[idx];
            if slot.count == 0 {
                return 0;
            }
            if slot.key == key {
                return slot.count;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Record one occurrence of `key` and return its new count.
    #[inline]
    fn increment(&mut self, key: u64) -> u32 {
        if self.slots.is_empty() {
            self.grow_to(64);
        }
        let mask = self.slots.len() - 1;
        let mut idx = (key as usize) & mask;
        loop {
            let slot = self.slots[idx];
            if slot.count == 0 {
                // Keep load ≤ 50 % so probe chains stay short; grow, then
                // restart the walk on the larger table.
                if (self.occupied + 1) * 2 > self.slots.len() {
                    self.grow_to(self.slots.len() * 2);
                    return self.increment(key);
                }
                self.slots[idx] = RepSlot { key, count: 1 };
                self.occupied += 1;
                return 1;
            }
            if slot.key == key {
                let count = slot.count + 1;
                self.slots[idx].count = count;
                return count;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Remove one occurrence of `key`, deleting the entry when its count hits
    /// zero. Missing keys are a no-op (defensive; apply/undo stay balanced).
    #[inline]
    fn decrement(&mut self, key: u64) {
        if self.slots.is_empty() {
            return;
        }
        let mask = self.slots.len() - 1;
        let mut idx = (key as usize) & mask;
        loop {
            let slot = self.slots[idx];
            if slot.count == 0 {
                return;
            }
            if slot.key == key {
                if slot.count > 1 {
                    self.slots[idx].count -= 1;
                } else {
                    self.remove_at(idx);
                }
                return;
            }
            idx = (idx + 1) & mask;
        }
    }

    /// Backward-shift deletion: move later cluster members into the hole so
    /// lookups for them still find their probe chain.
    fn remove_at(&mut self, mut hole: usize) {
        let mask = self.slots.len() - 1;
        self.slots[hole].count = 0;
        self.occupied -= 1;
        let mut i = (hole + 1) & mask;
        loop {
            if self.slots[i].count == 0 {
                break;
            }
            let ideal = (self.slots[i].key as usize) & mask;
            let dist_i = i.wrapping_sub(ideal) & mask;
            let dist_hole = hole.wrapping_sub(ideal) & mask;
            // The entry at `i` can slide into `hole` when the hole lies on its
            // probe path, i.e. strictly before `i` measured from its ideal slot.
            if dist_hole < dist_i {
                self.slots[hole] = self.slots[i];
                self.slots[i].count = 0;
                hole = i;
            }
            i = (i + 1) & mask;
        }
    }

    fn clear(&mut self) {
        self.slots.clear();
        self.occupied = 0;
    }
}

pub struct Board {
    pub cells: [Cell; NUM_SQUARES],
    pub side_to_move: u8,
    pub move_number: u32,
    /// Plies since last capture or promotion (for 500-move draw rule).
    pub no_progress_plies: u32,
    // Piece lists per color
    pub piece_list: [[u16; MAX_PIECES_PER_SIDE]; 2],
    pub piece_list_len: [usize; 2],
    // piece_count is intentionally omitted — it is always equal to
    // piece_list_len and keeping both in sync costs 2 writes per apply/undo.
    // Use piece_list_len[c] instead.
    // Royal piece tracking
    pub royal_list: [[u16; MAX_ROYALS]; 2],
    pub royal_count: [usize; 2],
    // O(1) reverse index: piece_index[sq] = position in piece_list for that square
    pub piece_index: [u16; NUM_SQUARES],
    // Incremental Zobrist hash — updated in apply_move/undo_move
    pub hash: u64,
    // ── INCREMENTAL MATERIAL SCORE ────────────────────────────────
    // Material score from Black's perspective, maintained incrementally
    // in apply_move/undo_move. Positive = Black has more material.
    // This makes material_score() O(1) instead of O(pieces).
    // Reference: Chess Programming Wiki, "Incremental Updates".
    pub material_score: i32,
    /// Incremental PSQT score from Black's perspective. Combines material,
    /// family weight, and zone bonuses. Makes `evaluate()` near O(1).
    pub psqt_score: i32,
    // Undo stack. Each entry also stores the parent position's hash (and the
    // parent's repetition count), which is what makes repetition detection
    // O(recent plies) instead of a hash-map probe per move.
    history: Vec<UndoInfo>,
    /// How many times the current position hash has occurred in the current
    /// game, including the current occurrence. Read at every node through
    /// `repetition_count()` / `repetition_reached()`; recomputed on apply by
    /// scanning the path since the last irreversible move and restored from
    /// `UndoInfo` on undo.
    current_repetition_count: u32,
    /// Optional NNUE network plus its incrementally-maintained accumulator
    /// (`Board::set_network`). `None` on the hand-crafted-eval path, which
    /// then pays nothing. apply/undo keep it in sync with O(L1) deltas per
    /// piece moved or captured and a fixed ring of undo snapshots.
    pub(crate) nnue: Option<Box<crate::eval::nnue::NnueState>>,
    // Preallocated side stack holding (square, cell) for every piece
    // captured on INTERMEDIATE squares of a range-capture move. apply_move
    // pushes, undo_move pops back to the move's `cap_base`. Never cleared
    // during the search → zero heap allocations per apply/undo.
    cap_stack: Vec<(u16, Cell)>,
    // ── OCCUPANCY ─────────────────────────────────────────────────
    // Friendly occupancy per color, used by the hand-crafted king-safety
    // term (`eval::king_safety`). Move generation uses `cells`/piece lists.
    pub occupancy: [Bitboard1296; 2], // [0]=BLACK, [1]=WHITE
}

impl Clone for Board {
    fn clone(&self) -> Self {
        Board {
            cells: self.cells,
            side_to_move: self.side_to_move,
            move_number: self.move_number,
            no_progress_plies: self.no_progress_plies,
            piece_list: self.piece_list,
            piece_list_len: self.piece_list_len,
            royal_list: self.royal_list,
            royal_count: self.royal_count,
            piece_index: self.piece_index,
            hash: self.hash,
            material_score: self.material_score,
            psqt_score: self.psqt_score,
            history: self.history.clone(),
            current_repetition_count: self.current_repetition_count,
            cap_stack: self.cap_stack.clone(),
            nnue: self.nnue.clone(),
            occupancy: self.occupancy,
        }
    }
}

impl Board {
    /// Cheap copy for search/movegen scratch work.
    ///
    /// The board state is copied exactly, but the undo history starts empty
    /// because legality filtering and search only need to push/pop the moves
    /// they try in the scratch board.
    #[inline]
    pub fn clone_without_history(&self) -> Self {
        Board {
            cells: self.cells,
            side_to_move: self.side_to_move,
            move_number: self.move_number,
            no_progress_plies: self.no_progress_plies,
            piece_list: self.piece_list,
            piece_list_len: self.piece_list_len,
            royal_list: self.royal_list,
            royal_count: self.royal_count,
            piece_index: self.piece_index,
            hash: self.hash,
            material_score: self.material_score,
            psqt_score: self.psqt_score,
            history: Vec::new(),
            current_repetition_count: 0,
            cap_stack: Vec::new(),
            nnue: self.nnue.as_ref().map(|st| Box::new(st.without_history())),
            occupancy: self.occupancy,
        }
    }
}

impl Board {
    /// Attach (or detach, with `None`) an NNUE network. The accumulator is
    /// rebuilt from the current position. While a network is attached,
    /// `evaluate()` uses it instead of the hand-crafted evaluator.
    pub fn set_network(&mut self, net: Option<std::sync::Arc<crate::eval::nnue::Network>>) {
        // Already attached (the accumulator is kept in sync by apply/undo).
        match (&self.nnue, &net) {
            (None, None) => return,
            (Some(st), Some(n)) if std::sync::Arc::ptr_eq(&st.net, n) => return,
            _ => {}
        }
        self.nnue = net.map(|n| Box::new(crate::eval::nnue::NnueState::new(n, &*self)));
    }

    /// Key of the transposition table: the position hash separated by
    /// evaluator, so entries searched with one network (or with the
    /// hand-crafted evaluator) are never reused by another. `hash` itself is
    /// untouched because repetition detection uses it.
    #[inline]
    pub fn tt_key(&self) -> u64 {
        self.hash ^ self.nnue.as_deref().map_or(0, |st| st.net.tt_salt)
    }

    /// Recompute the position hash from scratch, ignoring the incrementally
    /// maintained `hash` field.
    ///
    /// This is the oracle used by the fuzz/invariant tests: after any
    /// `apply_move`/`undo_move` pair, `self.hash` must equal this value. It is
    /// O(pieces) and never used on the search hot path.
    #[must_use]
    pub fn recompute_hash(&self) -> u64 {
        let mut h = 0u64;
        for (sq, &cell) in self.cells.iter().enumerate() {
            if cell != EMPTY_CELL {
                h ^= zobrist_piece_key(cell_piece(cell), sq, cell_color(cell));
            }
        }
        if self.side_to_move == WHITE {
            h ^= zobrist_side_key();
        }
        h
    }

    /// The attached network, if any.
    pub fn network(&self) -> Option<&std::sync::Arc<crate::eval::nnue::Network>> {
        self.nnue.as_deref().map(|st| &st.net)
    }

    /// Rebuild the NNUE accumulator after the cells were changed from outside
    /// apply/undo (setup, TSFEN decoding, tests). No-op without a network.
    pub(crate) fn nnue_reset(&mut self) {
        if let Some(mut st) = self.nnue.take() {
            st.reset(&*self);
            self.nnue = Some(st);
        }
    }

    #[inline]
    fn nnue_sub(&mut self, sq: usize, pt: u16, color: u8) {
        if let Some(st) = self.nnue.as_deref_mut() {
            let crate::eval::nnue::NnueState { net, acc, .. } = st;
            acc.sub(net, pt, color, sq);
        }
    }

    #[inline]
    fn nnue_add(&mut self, sq: usize, pt: u16, color: u8) {
        if let Some(st) = self.nnue.as_deref_mut() {
            let crate::eval::nnue::NnueState { net, acc, .. } = st;
            acc.add(net, pt, color, sq);
        }
    }
}

impl Board {
    pub fn new() -> Self {
        Board {
            cells: [EMPTY_CELL; NUM_SQUARES],
            side_to_move: BLACK,
            move_number: 1,
            no_progress_plies: 0,
            piece_list: [[INVALID_SQ; MAX_PIECES_PER_SIDE]; 2],
            piece_list_len: [0; 2],
            royal_list: [[INVALID_SQ; MAX_ROYALS]; 2],
            royal_count: [0; 2],
            piece_index: [INVALID_SQ; NUM_SQUARES],
            hash: 0,
            material_score: 0,
            psqt_score: 0,
            history: Vec::new(),
            current_repetition_count: 0,
            cap_stack: Vec::with_capacity(256),
            nnue: None,
            occupancy: [Bitboard1296::new(), Bitboard1296::new()],
        }
    }

    pub fn setup_initial(&mut self) {
        self.cells = [EMPTY_CELL; NUM_SQUARES];
        self.side_to_move = BLACK;
        self.move_number = 1;
        self.no_progress_plies = 0;
        self.piece_list = [[INVALID_SQ; MAX_PIECES_PER_SIDE]; 2];
        self.piece_list_len = [0; 2];
        self.royal_list = [[INVALID_SQ; MAX_ROYALS]; 2];
        self.royal_count = [0; 2];
        self.piece_index = [INVALID_SQ; NUM_SQUARES];
        self.hash = 0;
        self.material_score = 0;
        self.psqt_score = 0;
        self.history.clear();
        self.current_repetition_count = 0;
        self.cap_stack.clear();
        self.occupancy = [Bitboard1296::new(), Bitboard1296::new()];

        // Place Black's pieces (rows 24-35)
        for (rank_idx, rank_str) in pieces::SETUP_RANKS.iter().enumerate() {
            let rank_pieces = pieces::parse_setup_rank(rank_str);
            let row = 35 - rank_idx;
            for (col, piece_opt) in rank_pieces.iter().enumerate() {
                if let Some(pt) = piece_opt {
                    self.place_piece(row, col, *pt, BLACK);
                }
            }
        }

        // Place White's pieces (rows 0-11) — 180-degree rotation
        for (rank_idx, rank_str) in pieces::SETUP_RANKS.iter().enumerate() {
            let rank_pieces = pieces::parse_setup_rank(rank_str);
            let row = rank_idx;
            let len = rank_pieces.len();
            for (col, piece_opt) in rank_pieces.iter().enumerate() {
                if let Some(pt) = piece_opt {
                    self.place_piece(row, len - 1 - col, *pt, WHITE);
                }
            }
        }
        self.nnue_reset();
        // Record the initial position for repetition detection.
        self.record_repetition();
    }

    fn place_piece(&mut self, row: usize, col: usize, pt: u16, color: u8) {
        let sq = sq_index(row, col);
        self.cells[sq] = make_cell(pt, color);
        let c = color as usize;

        let idx = self.piece_list_len[c];
        self.piece_index[sq] = idx as u16;
        self.piece_list[c][idx] = sq as u16;
        self.piece_list_len[c] = idx + 1;

        // Update occupancy
        self.occupancy[c].set_usize(sq);

        // Update incremental material score
        let val = pieces::value(pt);
        if color == BLACK {
            self.material_score += val;
        } else {
            self.material_score -= val;
        }

        // Update incremental PSQT score
        let psq = psqt::psqt(pt, sq, color);
        if color == BLACK {
            self.psqt_score += psq;
        } else {
            self.psqt_score -= psq;
        }

        if pieces::is_royal(pt) {
            let ri = self.royal_count[c];
            self.royal_list[c][ri] = sq as u16;
            self.royal_count[c] = ri + 1;
        }

        self.hash ^= zobrist_piece_key(pt, sq, color);
    }

    /// Apply a move to the board, updating all incremental state.
    ///
    /// # Safety / Panics
    ///
    /// The caller must ensure `m` is a legal move in the current position.
    /// Panics if the NNUE accumulator is enabled but `None` (internal
    /// inconsistency), or if the board state is corrupted.
    pub fn apply_move(&mut self, m: &Move) {
        let from = m.from_sq as usize;
        let to = m.to_sq as usize;
        let from_cell = self.cells[from];
        let to_cell = self.cells[to];
        let pt = cell_piece(from_cell);
        let color = cell_color(from_cell);
        let c = color as usize;

        // Resolve both lazy tables once for the whole move. Each helper below
        // updates PSQT and the Zobrist hash, so without this the same
        // `OnceLock` state check runs several times per move.
        let psqt_tab = psqt::table();
        let zb = zobrist_table();

        // ── NNUE: remember the accumulator for undo (ring, no allocation) ──
        let nnue_on = self.nnue.is_some();
        if nnue_on {
            match self.nnue.as_deref_mut() {
                Some(st) => st.push_snapshot(),
                None => panic!("nnue must be Some when push_snapshot is called"),
            }
        }

        let mut undo = UndoInfo {
            from_sq: m.from_sq,
            to_sq: m.to_sq,
            from_cell,
            to_cell,
            side: self.side_to_move,
            move_number: self.move_number,
            mid_sq: m.mid_sq,
            mid_cell: EMPTY_CELL,
            cap_base: self.cap_stack.len(),
            no_progress_plies: self.no_progress_plies,
            hash: self.hash,
            material_score: self.material_score,
            psqt_score: self.psqt_score,
            repetition_count: self.current_repetition_count,
        };

        let is_capture = to_cell != EMPTY_CELL
            || m.mid_sq != INVALID_SQ
            || (m.range_cap && (m.caps_value != 0 || m.captured_piece != 0))
            || m.is_igui;
        if is_capture || m.promotion {
            self.no_progress_plies = 0;
        } else {
            self.no_progress_plies += 1;
        }

        self.apply_range_captures(m, from, to, nnue_on, psqt_tab, zb);

        self.apply_mid_capture(m, &mut undo, nnue_on, psqt_tab, zb);

        // Igui: the mover stays on `from` (the victim was already removed by
        // the mid-capture block). Only the optional in-place promotion is
        // handled here — the mover itself must NOT be captured.
        if m.is_igui {
            self.apply_igui(m, undo, from, pt, color, c, nnue_on, psqt_tab, zb);
            return;
        }

        self.remove_mover(from, pt, color, c, nnue_on, psqt_tab, zb);
        self.capture_destination(to, to_cell, nnue_on, psqt_tab, zb);

        self.place_mover(m, to, pt, color, c, nnue_on, psqt_tab, zb);

        self.side_to_move = 1 - self.side_to_move;
        self.hash ^= zb.side_key();
        if self.side_to_move == BLACK {
            self.move_number += 1;
        }
        self.history.push(undo);
        self.record_repetition();
    }

    /// Remove every piece along a range-capture ray (strictly between origin
    /// and destination), updating all incremental state.
    fn apply_range_captures(
        &mut self,
        m: &Move,
        from: usize,
        to: usize,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        if !m.range_cap {
            return;
        }
        let fr = (from / BOARD_SIZE) as i32;
        let fc = (from % BOARD_SIZE) as i32;
        let tr = (to / BOARD_SIZE) as i32;
        let tc = (to % BOARD_SIZE) as i32;
        let dr = (tr - fr).signum();
        let dc = (tc - fc).signum();
        let (mut r, mut c) = (fr + dr, fc + dc);
        while (r, c) != (tr, tc) {
            let sq = (r * BOARD_SIZE as i32 + c) as u16;
            let sq_us = sq as usize;
            let cap_cell = self.cells[sq_us];
            if cap_cell != EMPTY_CELL {
                let cap_pt = cell_piece(cap_cell);
                let cap_c = cell_color(cap_cell);
                let cap_c_usize = cap_c as usize;
                self.hash ^= zb.piece_key(cap_pt, sq_us, cap_c);
                let cap_val = pieces::value(cap_pt);
                let cap_psq = psqt::lookup(psqt_tab, cap_pt, sq_us, cap_c);
                if cap_c == BLACK {
                    self.material_score -= cap_val;
                    self.psqt_score -= cap_psq;
                } else {
                    self.material_score += cap_val;
                    self.psqt_score += cap_psq;
                }
                self.remove_piece_from_lists(sq_us, cap_pt, cap_c_usize);
                self.cells[sq_us] = EMPTY_CELL;
                self.cap_stack.push((sq, cap_cell));
                if nnue_on {
                    self.nnue_sub(sq_us, cap_pt, cap_c);
                }
            }
            r += dr;
            c += dc;
        }
    }

    /// Remove the lion's mid-captured piece, recording it in `undo`.
    fn apply_mid_capture(
        &mut self,
        m: &Move,
        undo: &mut UndoInfo,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        if m.mid_sq == INVALID_SQ {
            return;
        }
        let msq = m.mid_sq as usize;
        undo.mid_cell = self.cells[msq];
        if undo.mid_cell != EMPTY_CELL {
            let mid_pt = cell_piece(undo.mid_cell);
            let mid_c = cell_color(undo.mid_cell);
            self.hash ^= zb.piece_key(mid_pt, msq, mid_c);
            let mid_val = pieces::value(mid_pt);
            let mid_psq = psqt::lookup(psqt_tab, mid_pt, msq, mid_c);
            if mid_c == BLACK {
                self.material_score -= mid_val;
                self.psqt_score -= mid_psq;
            } else {
                self.material_score += mid_val;
                self.psqt_score += mid_psq;
            }
            self.remove_piece_from_lists(msq, mid_pt, mid_c as usize);
            if nnue_on {
                self.nnue_sub(msq, mid_pt, mid_c);
            }
        }
        self.cells[msq] = EMPTY_CELL;
    }

    /// Finish an igui move: optional in-place promotion, then side swap.
    fn apply_igui(
        &mut self,
        m: &Move,
        undo: UndoInfo,
        from: usize,
        pt: u16,
        color: u8,
        c: usize,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        if m.promotion {
            if let Some(promo_pt) = pieces::promotes_to(pt) {
                if nnue_on {
                    self.nnue_sub(from, pt, color);
                    self.nnue_add(from, promo_pt, color);
                }
                self.hash ^= zb.piece_key(pt, from, color);
                let delta = pieces::value(promo_pt) - pieces::value(pt);
                if color == BLACK {
                    self.material_score += delta;
                } else {
                    self.material_score -= delta;
                }
                let psq_delta = psqt::lookup(psqt_tab, promo_pt, from, color)
                    - psqt::lookup(psqt_tab, pt, from, color);
                if color == BLACK {
                    self.psqt_score += psq_delta;
                } else {
                    self.psqt_score -= psq_delta;
                }
                self.cells[from] = make_cell(promo_pt, color);
                self.hash ^= zb.piece_key(promo_pt, from, color);
                self.update_royal_status(from, pt, promo_pt, c);
            }
        }
        self.side_to_move = 1 - self.side_to_move;
        self.hash ^= zb.side_key();
        if self.side_to_move == BLACK {
            self.move_number += 1;
        }
        self.history.push(undo);
        self.record_repetition();
    }

    /// Remove the moving piece from its origin square.
    fn remove_mover(
        &mut self,
        from: usize,
        pt: u16,
        color: u8,
        c: usize,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        self.hash ^= zb.piece_key(pt, from, color);
        self.cells[from] = EMPTY_CELL;
        self.remove_sq_from_piece_list(from, c);
        let from_psq = psqt::lookup(psqt_tab, pt, from, color);
        if color == BLACK {
            self.psqt_score -= from_psq;
        } else {
            self.psqt_score += from_psq;
        }
        self.occupancy[c].clear_usize(from);
        if pieces::is_royal(pt) {
            self.remove_sq_from_royal_list(from, c);
        }
        if nnue_on {
            self.nnue_sub(from, pt, color);
        }
    }

    /// Capture the destination piece, if any.
    fn capture_destination(
        &mut self,
        to: usize,
        to_cell: Cell,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        if to_cell == EMPTY_CELL {
            return;
        }
        let cap_pt = cell_piece(to_cell);
        let cap_c = cell_color(to_cell);
        let cap_c_usize = cap_c as usize;
        self.hash ^= zb.piece_key(cap_pt, to, cap_c);
        let cap_val = pieces::value(cap_pt);
        let cap_psq = psqt::lookup(psqt_tab, cap_pt, to, cap_c);
        if cap_c == BLACK {
            self.material_score -= cap_val;
            self.psqt_score -= cap_psq;
        } else {
            self.material_score += cap_val;
            self.psqt_score += cap_psq;
        }
        self.remove_piece_from_lists(to, cap_pt, cap_c_usize);
        if nnue_on {
            self.nnue_sub(to, cap_pt, cap_c);
        }
    }

    /// Place the (possibly promoted) mover on the destination square.
    fn place_mover(
        &mut self,
        m: &Move,
        to: usize,
        pt: u16,
        color: u8,
        c: usize,
        nnue_on: bool,
        psqt_tab: &PsqtTable,
        zb: &ZobristTable,
    ) {
        let final_pt = if m.promotion {
            pieces::promotes_to(pt).unwrap_or(pt)
        } else {
            pt
        };
        if m.promotion && final_pt != pt {
            let delta = pieces::value(final_pt) - pieces::value(pt);
            if color == BLACK {
                self.material_score += delta;
            } else {
                self.material_score -= delta;
            }
        }
        let to_psq = psqt::lookup(psqt_tab, final_pt, to, color);
        if color == BLACK {
            self.psqt_score += to_psq;
        } else {
            self.psqt_score -= to_psq;
        }
        if nnue_on {
            self.nnue_add(to, final_pt, color);
        }
        self.hash ^= zb.piece_key(final_pt, to, color);
        self.cells[to] = make_cell(final_pt, color);
        self.add_sq_to_piece_list(to, c);
        self.occupancy[c].set_usize(to);
        if pieces::is_royal(final_pt) {
            let ri = self.royal_count[c];
            self.royal_list[c][ri] = to as u16;
            self.royal_count[c] = ri + 1;
        }
    }

    /// Undo the last move, restoring all incremental state.
    ///
    /// # Panics
    ///
    /// Panics if the capture stack is empty when it shouldn't be
    /// (internal inconsistency).
    pub fn undo_move(&mut self) -> bool {
        let Some(undo) = self.history.pop() else {
            return false;
        };

        // The parent's repetition count was snapshotted in `undo`, so undo
        // only has to restore it; nothing to un-count. See `record_repetition`
        // for why the count is derived from the live path instead of a map.
        self.hash = undo.hash;
        // Restore the cached count for the position we are returning to.
        self.current_repetition_count = undo.repetition_count;
        self.side_to_move = undo.side;
        self.move_number = undo.move_number;
        self.no_progress_plies = undo.no_progress_plies;
        self.material_score = undo.material_score;
        self.psqt_score = undo.psqt_score;
        // Restore the pre-move NNUE accumulator (O(1) from the snapshot ring).
        // If the ring is exhausted (undoing further back than SNAPSHOT_RING
        // plies) the accumulator is rebuilt from the restored board below.
        let nnue_refresh = match self.nnue.as_deref_mut() {
            Some(st) => !st.pop_snapshot(),
            None => false,
        };

        let from = undo.from_sq as usize;
        let to = undo.to_sq as usize;

        // Igui: fall back to rebuild (rare)
        if undo.from_sq == undo.to_sq {
            self.cells[from] = undo.from_cell;
            if undo.mid_sq != INVALID_SQ {
                self.cells[undo.mid_sq as usize] = undo.mid_cell;
            }
            self.rebuild_lists();
            if nnue_refresh {
                self.nnue_reset();
            }
            return true;
        }

        // ── Incremental undo ─────────────────────────────────────────────
        self.undo_restore_squares(&undo, from, to);
        self.undo_restore_range_captures(&undo);

        if nnue_refresh {
            self.nnue_reset();
        }
        true
    }

    /// Restore the mover, captured piece and lion mid-capture squares.
    fn undo_restore_squares(&mut self, undo: &UndoInfo, from: usize, to: usize) {
        // 1. Remove piece from destination
        let dest_cell = self.cells[to];
        if dest_cell != EMPTY_CELL {
            let dest_pt = cell_piece(dest_cell);
            let dest_c = cell_color(dest_cell) as usize;
            self.remove_sq_from_piece_list(to, dest_c);
            self.occupancy[dest_c].clear_usize(to);
            if pieces::is_royal(dest_pt) {
                self.remove_sq_from_royal_list(to, dest_c);
            }
            self.cells[to] = EMPTY_CELL;
        }

        // 2. Restore original piece at origin
        let orig_pt = cell_piece(undo.from_cell);
        let orig_c = cell_color(undo.from_cell) as usize;
        self.cells[from] = undo.from_cell;
        self.add_sq_to_piece_list(from, orig_c);
        self.occupancy[orig_c].set_usize(from);
        if pieces::is_royal(orig_pt) {
            self.royal_list[orig_c][self.royal_count[orig_c]] = from as u16;
            self.royal_count[orig_c] += 1;
        }

        // 3. Restore captured piece at destination
        if undo.to_cell != EMPTY_CELL {
            self.restore_piece(to, undo.to_cell);
        }

        // 4. Restore mid-capture (lion)
        if undo.mid_sq != INVALID_SQ && undo.mid_cell != EMPTY_CELL {
            self.restore_piece(undo.mid_sq as usize, undo.mid_cell);
        }
    }

    /// Re-insert a saved cell into the piece lists, occupancy and royal list.
    fn restore_piece(&mut self, sq: usize, cell: Cell) {
        let pt = cell_piece(cell);
        let c = cell_color(cell) as usize;
        self.cells[sq] = cell;
        self.add_sq_to_piece_list(sq, c);
        self.occupancy[c].set_usize(sq);
        if pieces::is_royal(pt) {
            self.royal_list[c][self.royal_count[c]] = sq as u16;
            self.royal_count[c] += 1;
        }
    }

    /// Restore every piece removed along a range-capture ray.
    fn undo_restore_range_captures(&mut self, undo: &UndoInfo) {
        while self.cap_stack.len() > undo.cap_base {
            let Some((sq, cell)) = self.cap_stack.pop() else {
                panic!("cap_stack should not be empty at this point");
            };
            self.restore_piece(sq as usize, cell);
        }
    }

    pub fn rebuild_lists_pub(&mut self) {
        self.rebuild_lists();
        self.nnue_reset();
    }

    fn rebuild_lists(&mut self) {
        self.piece_list_len = [0; 2];
        self.royal_count = [0; 2];
        self.occupancy = [Bitboard1296::new(), Bitboard1296::new()];
        self.material_score = 0;
        self.psqt_score = 0;

        let psqt_tab = psqt::table();
        for sq in 0..NUM_SQUARES {
            let cell = self.cells[sq];
            if cell == EMPTY_CELL {
                self.piece_index[sq] = INVALID_SQ;
            } else {
                let pt = cell_piece(cell);
                let color = cell_color(cell);
                let c = color as usize;
                let idx = self.piece_list_len[c];
                self.piece_index[sq] = idx as u16;
                self.piece_list[c][idx] = sq as u16;
                self.piece_list_len[c] = idx + 1;
                self.occupancy[c].set_usize(sq);
                // Rebuild material score
                let val = pieces::value(pt);
                if color == BLACK {
                    self.material_score += val;
                } else {
                    self.material_score -= val;
                }
                // Rebuild PSQT score
                let psq = psqt::lookup(psqt_tab, pt, sq, color);
                if color == BLACK {
                    self.psqt_score += psq;
                } else {
                    self.psqt_score -= psq;
                }
                if pieces::is_royal(pt) {
                    let ri = self.royal_count[c];
                    self.royal_list[c][ri] = sq as u16;
                    self.royal_count[c] = ri + 1;
                }
            }
        }

        // The incremental hash is the other piece of derived state that must
        // match the cells exactly: TSFEN parsing and the other `rebuild`
        // callers start from `hash = 0`, and a stale hash silently breaks
        // repetition detection and transposition-table lookups.
        self.hash = self.recompute_hash();
    }

    /// Remove a known non-empty piece from occupancy, piece list and royal list.
    /// Caller is responsible for updating hash/material/psqt/nnue and clearing
    /// the cell when appropriate.
    #[inline]
    fn remove_piece_from_lists(&mut self, sq: usize, pt: u16, color: usize) {
        self.occupancy[color].clear_usize(sq);
        self.remove_sq_from_piece_list(sq, color);
        if pieces::is_royal(pt) {
            self.remove_sq_from_royal_list(sq, color);
        }
    }

    // O(1) removal using piece_index. This runs for every piece moved or
    // captured, so the index bounds checks are pure overhead: squares come
    // from the board and the colour is always 0 or 1.
    fn remove_sq_from_piece_list(&mut self, sq: usize, color: usize) {
        let c = color & 1;
        debug_assert!(sq < NUM_SQUARES);
        // SAFETY: `sq` is a board square and `c` is 0 or 1 (see above).
        unsafe {
            let idx = *self.piece_index.get_unchecked(sq) as usize;
            let len = *self.piece_list_len.get_unchecked(c);
            if idx >= len {
                return;
            }
            let list = self.piece_list.get_unchecked_mut(c);
            let last_sq = *list.get_unchecked(len - 1) as usize;
            *list.get_unchecked_mut(idx) = last_sq as u16;
            *self.piece_index.get_unchecked_mut(last_sq) = idx as u16;
            *list.get_unchecked_mut(len - 1) = INVALID_SQ;
            *self.piece_index.get_unchecked_mut(sq) = INVALID_SQ;
            *self.piece_list_len.get_unchecked_mut(c) = len - 1;
        }
    }

    fn remove_sq_from_royal_list(&mut self, sq: usize, color: usize) {
        let sq16 = sq as u16;
        let len = self.royal_count[color];
        for i in 0..len {
            if self.royal_list[color][i] == sq16 {
                self.royal_list[color][i] = self.royal_list[color][len - 1];
                self.royal_list[color][len - 1] = INVALID_SQ;
                self.royal_count[color] = len - 1;
                return;
            }
        }
    }

    fn add_sq_to_piece_list(&mut self, sq: usize, color: usize) {
        let c = color & 1;
        debug_assert!(sq < NUM_SQUARES);
        // SAFETY: `sq` is a board square and `c` is 0 or 1 (see above).
        unsafe {
            let idx = *self.piece_list_len.get_unchecked(c);
            if idx >= MAX_PIECES_PER_SIDE {
                return;
            }
            *self.piece_index.get_unchecked_mut(sq) = idx as u16;
            *self.piece_list.get_unchecked_mut(c).get_unchecked_mut(idx) = sq as u16;
            *self.piece_list_len.get_unchecked_mut(c) = idx + 1;
        }
    }

    fn update_royal_status(&mut self, sq: usize, old_pt: u16, new_pt: u16, color: usize) {
        if pieces::is_royal(old_pt) && !pieces::is_royal(new_pt) {
            self.remove_sq_from_royal_list(sq, color);
        } else if !pieces::is_royal(old_pt) && pieces::is_royal(new_pt) {
            let ri = self.royal_count[color];
            self.royal_list[color][ri] = sq as u16;
            self.royal_count[color] = ri + 1;
        }
    }

    pub fn king_square(&self, color: u8) -> u16 {
        let c = color as usize;
        let n = self.royal_count[c];
        if n == 0 {
            return INVALID_SQ;
        }
        // Canonical choice, independent of how the position was built
        // (`setup_initial` and TSFEN loading fill `royal_list` in different
        // orders): the King piece when present among the royals, otherwise
        // the lowest square. `king_safety` therefore scores the same
        // position identically whether it was constructed or loaded.
        let king_type = crate::pieces::king_id();
        let mut lowest = INVALID_SQ;
        for i in 0..n {
            let sq = self.royal_list[c][i];
            if sq == INVALID_SQ {
                continue;
            }
            if sq < lowest {
                lowest = sq;
            }
            if let Some(kt) = king_type {
                if cell_piece(self.cells[sq as usize]) == kt {
                    return sq;
                }
            }
        }
        if lowest == INVALID_SQ {
            self.royal_list[c][0]
        } else {
            lowest
        }
    }

    pub fn game_result(&self) -> Option<GameResult> {
        let b = self.royal_count[BLACK as usize] > 0;
        let w = self.royal_count[WHITE as usize] > 0;
        match (b, w) {
            (true, true) => {
                if self.no_progress_plies >= DRAW_PLIES || self.repetition_reached() {
                    Some(GameResult::Draw)
                } else {
                    None
                }
            }
            (true, false) => Some(GameResult::BlackWins),
            (false, true) => Some(GameResult::WhiteWins),
            (false, false) => Some(GameResult::Draw),
        }
    }

    /// Count how often the current position has occurred in the current game.
    ///
    /// Called at the end of `apply_move`, `apply_igui` and `null_move`, and
    /// once while building the starting position.
    ///
    /// Instead of maintaining a global `hash -> count` map (one random probe
    /// per apply *and* per undo, on a table that grows with the whole search),
    /// this walks the undo stack backwards. Captures and promotions are
    /// irreversible, so no earlier position can be equal to the current one
    /// across them; `no_progress_plies` is exactly the number of plies since
    /// the last such move, which bounds the walk to the recent tail of the
    /// path. That tail is contiguous and cache-hot, and typical windows are a
    /// handful of plies.
    ///
    /// The parent's count travels in `UndoInfo`, so undo is a plain restore.
    #[inline]
    pub fn record_repetition(&mut self) {
        let hash = self.hash;
        let window = (self.no_progress_plies as usize).min(self.history.len());
        let start = self.history.len() - window;
        let mut count = 1u32;
        for undo in self.history[start..].iter().rev() {
            if undo.hash == hash {
                count += 1;
            }
        }
        self.current_repetition_count = count;
    }

    /// How many times the current position (side to move included) has
    /// occurred in this game, including the current occurrence.
    #[must_use]
    #[inline]
    pub fn repetition_count(&self) -> u32 {
        self.current_repetition_count
    }

    /// True when the current position has occurred `REPETITION_LIMIT` times
    /// (three-fold repetition by default). The engine treats this as a draw
    /// and should avoid moves that lead into it.
    #[must_use]
    #[inline]
    pub fn repetition_reached(&self) -> bool {
        self.repetition_count() >= crate::types::REPETITION_LIMIT
    }

    pub fn display(&self) -> String {
        let mut s = String::new();
        for r in 0..BOARD_SIZE {
            let _ = write!(s, "{:2} ", BOARD_SIZE - r);
            for c in 0..BOARD_SIZE {
                let cell = self.cells[sq_index(r, c)];
                if cell == EMPTY_CELL {
                    s.push_str(".. ");
                } else {
                    let pt = cell_piece(cell);
                    let color = cell_color(cell);
                    let prefix = if color == WHITE { 'v' } else { '^' };
                    let ab = pieces::abbrev(pt);
                    s.push(prefix);
                    let _ = write!(s, "{:<2}", &ab[..ab.len().min(2)]);
                }
            }
            s.push('\n');
        }
        s
    }

    pub fn null_move(&mut self) {
        let undo = UndoInfo {
            from_sq: INVALID_SQ,
            to_sq: INVALID_SQ,
            from_cell: EMPTY_CELL,
            to_cell: EMPTY_CELL,
            side: self.side_to_move,
            move_number: self.move_number,
            mid_sq: INVALID_SQ,
            mid_cell: EMPTY_CELL,
            cap_base: self.cap_stack.len(),
            no_progress_plies: self.no_progress_plies,
            hash: self.hash,
            material_score: self.material_score,
            psqt_score: self.psqt_score,
            repetition_count: self.current_repetition_count,
        };
        self.no_progress_plies += 1;
        self.side_to_move = 1 - self.side_to_move;
        self.hash ^= zobrist_side_key();
        if self.side_to_move == BLACK {
            self.move_number += 1;
        }
        self.history.push(undo);
        self.record_repetition();
    }

    pub fn undo_null_move(&mut self) {
        if let Some(undo) = self.history.pop() {
            self.hash = undo.hash;
            // Restore the cached count for the position we are returning to.
            self.current_repetition_count = undo.repetition_count;
            self.side_to_move = undo.side;
            self.move_number = undo.move_number;
            self.no_progress_plies = undo.no_progress_plies;
            self.material_score = undo.material_score;
            self.psqt_score = undo.psqt_score;
        }
    }
}

#[cfg(test)]
mod repetition_map_tests {
    use super::RepetitionMap;
    use std::collections::HashMap;

    #[test]
    fn increment_get_decrement_and_delete() {
        let mut map = RepetitionMap::default();
        assert_eq!(map.get(42), 0);
        assert_eq!(map.increment(42), 1);
        assert_eq!(map.increment(42), 2);
        assert_eq!(map.get(42), 2);
        map.decrement(42);
        assert_eq!(map.get(42), 1);
        map.decrement(42);
        assert_eq!(map.get(42), 0);
        // Deleting a missing key must not corrupt the table.
        map.decrement(42);
        assert_eq!(map.get(42), 0);
    }

    #[test]
    fn colliding_keys_survive_backward_shift_deletion() {
        // All keys share their low six bits, so they collide in a 64-slot
        // table and form one long probe cluster. Deleting from the middle must
        // keep the later keys reachable.
        let mut map = RepetitionMap::default();
        let keys: Vec<u64> = (0..20u64).map(|i| 1 + (i << 6)).collect();
        for &k in &keys {
            map.increment(k);
            map.increment(k);
        }
        map.decrement(keys[0]);
        map.decrement(keys[0]); // fully removes the first key
        assert_eq!(map.get(keys[0]), 0);
        for &k in &keys[1..] {
            assert_eq!(map.get(k), 2, "key {k} lost after deletion");
        }
    }

    #[test]
    fn matches_hashmap_under_push_pop_stress() {
        let mut map = RepetitionMap::default();
        let mut model: HashMap<u64, u32> = HashMap::new();
        let mut history: Vec<u64> = Vec::new();
        // Simple deterministic LCG; keys deliberately hit few low bits so the
        // table sees collisions, resizes and deletes.
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 40) & 0x3F
        };
        for _ in 0..4_000 {
            if !history.is_empty() && next() % 3 == 0 {
                let Some(k) = history.pop() else { break };
                map.decrement(k);
                let remove = if let Some(count) = model.get_mut(&k) {
                    *count -= 1;
                    *count == 0
                } else {
                    false
                };
                if remove {
                    model.remove(&k);
                }
            } else {
                let k = next();
                history.push(k);
                let expected = if let Some(c) = model.get_mut(&k) {
                    *c += 1;
                    *c
                } else {
                    model.insert(k, 1);
                    1
                };
                assert_eq!(map.increment(k), expected);
            }
            for &k in &history {
                assert_eq!(map.get(k), model.get(&k).copied().unwrap_or(0));
            }
        }
        for &k in history.iter().rev() {
            map.decrement(k);
        }
        for k in 0..64 {
            assert_eq!(map.get(k), 0);
        }
    }
}

#[cfg(test)]
mod repetition_tests {
    use super::Board;
    use crate::types::Move;

    /// Reference count from the full live path (root included), independent
    /// of the `no_progress_plies` window used by `record_repetition`. Across a
    /// capture/promotion no two positions can be equal, so the full-path count
    /// must agree with the windowed one.
    fn reference_count(path: &[u64], hash: u64) -> u32 {
        1 + path.iter().filter(|&&h| h == hash).count() as u32
    }

    #[test]
    #[allow(clippy::cognitive_complexity)] // one linear scenario is clearer than split helpers
    fn path_scan_matches_full_path_reference_over_random_walk() {
        let mut board = Board::new();
        board.setup_initial();
        // Root hash is not on the undo stack; carry it in the reference path.
        let mut path: Vec<u64> = vec![board.hash];
        assert_eq!(board.repetition_count(), reference_count(&[], board.hash));

        // Deterministic LCG so failures are reproducible.
        let mut state = 0x0BAD_C0DE_1234_5678u64;
        let mut next = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state
        };

        let mut applied: Vec<(u64, u32)> = Vec::new();
        let mut saw_capture = false;
        let mut saw_promotion = false;
        for _ in 0..48 {
            let moves = crate::movegen::generate_legal_moves(&board);
            if moves.is_empty() {
                break;
            }
            let mv: &Move = &moves[(next() as usize) % moves.len()];
            if mv.captured_piece != 0 || mv.caps_value != 0 {
                saw_capture = true;
            }
            if mv.promotion {
                saw_promotion = true;
            }
            let parent_count = board.repetition_count();
            board.apply_move(mv);
            path.push(board.hash);
            assert_eq!(
                board.repetition_count(),
                reference_count(&path[..path.len() - 1], board.hash),
                "apply: path scan disagreed with full-path count"
            );
            applied.push((board.hash, parent_count));
        }
        assert!(saw_capture, "random walk never captured; weak test");
        assert!(saw_promotion, "random walk never promoted; weak test");

        // Undo must restore the parent counts exactly and stay consistent with
        // the shrinking reference path.
        while let Some((child_hash, parent_count)) = applied.pop() {
            path.pop();
            assert!(board.undo_move());
            let Some(&root) = path.last() else {
                panic!("root remains")
            };
            assert_eq!(board.hash, root);
            assert_eq!(
                board.repetition_count(),
                parent_count,
                "undo: restored count diverged for child {child_hash:#x}"
            );
            assert_eq!(
                board.repetition_count(),
                reference_count(&path[..path.len() - 1], board.hash)
            );
        }
        assert_eq!(board.repetition_count(), 1);
    }
}
