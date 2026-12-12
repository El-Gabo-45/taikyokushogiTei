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

//! Lock-free bucketed transposition table, with a runtime-configurable size.
//!
//! Layout: `buckets` buckets × `TT_BUCKET_WIDTH` entries; each entry is TWO
//! `AtomicU64` slots — hash and payload. Payload is published BEFORE the hash
//! (Release) and re-verified after read (Acquire) so concurrent writers
//! (Lazy SMP) never yield a torn entry: a reader that sees the hash is
//! guaranteed to see at least that data snapshot.
//!
//! ## Sizing
//! The table used to be a hard-coded `1 << 22` buckets (~256 MiB) allocated
//! lazily from a `OnceLock`: a 256 MiB floor for *every* process (unit tests,
//! each self-play worker, small CLI runs) with no way to ask for less. The
//! storage now lives behind an `RwLock<Arc<TtStorage>>`:
//!
//! * a search takes one [`TtSnapshot`] up front (a single read lock plus an
//!   `Arc` clone) and then probes/stores lock-free through the atomic slots, and
//! * [`Tt::resize_mb`] takes the write lock, installs a fresh table and bumps
//!   the generation. In-flight snapshots keep the old `Arc` alive, so resizing
//!   is race-free and can happen between iterations of a running search.
//!
//! The default is adaptive: low-memory systems and 32-bit/Android builds use
//! smaller tables, while normal 64-bit desktops retain a 256 MiB ceiling.
//! [`super::set_hash_mb`] lets a caller pick something else, and because the
//! table persists across searches it can be resized between iterations.

use super::params;
use crate::eval::MATE_SCORE;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

/// Shared, lazily-initialized TT storage.
type SharedTt = OnceLock<RwLock<Arc<TtStorage>>>;

#[derive(Clone, Copy, Debug)]
pub(crate) struct TTEntry {
    pub score: i32,
    pub depth: i8,
    /// 0=EXACT, 1=LOWERBOUND (≥beta), 2=UPPERBOUND (≤alpha)
    pub flag: u8,
    pub generation: u8,
    pub best_move: u32,
    /// Position is in check (cached to avoid re-checking). Always false in
    /// Taikyoku (no check exists — SPEC §7.3); kept for chess-style engines.
    pub in_check: bool,
}

/// One table instance. Immutable once built, so an `Arc` swap under the write
/// lock is enough to "resize" while earlier readers finish their lookup.
struct TtStorage {
    slots: Box<[AtomicU64]>,
    /// Power-of-two bucket count; the hash is masked with `buckets - 1`.
    buckets: usize,
    mb: usize,
}

impl TtStorage {
    fn with_mb(mb: usize) -> Self {
        let mb = mb.clamp(params::TT_MIN_MB, params::tt_max_mb());
        let bytes = mb * 1024 * 1024;
        let want_slots =
            (bytes / std::mem::size_of::<AtomicU64>()).max(2 * params::TT_BUCKET_WIDTH);
        // Bucket count must be a power of two so the probe masks instead of
        // dividing. Round DOWN so we never allocate more than requested.
        let buckets = (want_slots / (params::TT_BUCKET_WIDTH * 2)).max(1);
        let buckets = 1usize << (usize::BITS - 1 - buckets.leading_zeros());
        // (1 << 62) buckets would overflow on the multiply below; the MiB
        // clamp already prevents that, but keep the guard explicit.
        let buckets = buckets.max(1);
        let slots: Box<[AtomicU64]> = (0..buckets * params::TT_BUCKET_WIDTH * 2)
            .map(|_| AtomicU64::new(0))
            .collect();
        let mb = (slots.len() * std::mem::size_of::<AtomicU64>()) / (1024 * 1024);
        TtStorage { slots, buckets, mb }
    }

    /// Actual size in MiB after the power-of-two rounding.
    fn actual_mb(&self) -> usize {
        self.mb
    }
}

/// A transposition table. The searcher owns one (Lazy SMP workers share it
/// through an `Arc`); nothing here is process-global, so two searches — two
/// threads, two tests, a UI next to a match runner — can never read each
/// other's entries.
pub(crate) struct Tt {
    /// `None` until the first lookup, so a searcher that never searches never
    /// pays for the adaptive table allocated by the platform policy.
    storage: SharedTt,
    /// Bumped once per search; entries from older generations lose the
    /// replace race, which ages the table without clearing it.
    generation: AtomicU64,
}

impl Tt {
    pub fn new() -> Self {
        Tt {
            storage: OnceLock::new(),
            generation: AtomicU64::new(1),
        }
    }

    #[inline]
    fn storage(&self) -> &RwLock<Arc<TtStorage>> {
        self.storage
            .get_or_init(|| RwLock::new(Arc::new(TtStorage::with_mb(params::tt_default_mb()))))
    }

    /// Take a read guard, ignoring poisoning: a panicking search must not
    /// brick the table for the rest of the process (the release profile is
    /// `panic = "abort"`, but the test profile unwinds).
    #[inline]
    fn read_table(&self) -> std::sync::RwLockReadGuard<'_, Arc<TtStorage>> {
        self.storage()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[inline]
fn bucket_index(hash: u64, buckets: usize) -> usize {
    ((hash as usize) & (buckets - 1)) * params::TT_BUCKET_WIDTH * 2
}

const TT_MOVE_MASK: u64 = (1 << 25) - 1;
const TT_CHECK_MASK: u64 = 1 << 25;

/// Score field: 21 bits. The old 16-bit field clamped at ±`32_000`, which
/// silently destroyed mate scores (`MATE_SCORE` is `1_000_000`) and any large
/// evaluation. 21 bits hold ±`1_048_575`, enough for `MATE_SCORE` plus the ply
/// offset applied by [`score_to_tt`].
const TT_SCORE_BITS: u32 = 21;
const TT_SCORE_MASK: u64 = (1 << TT_SCORE_BITS) - 1;
const TT_SCORE_SHIFT: u32 = 43;
const TT_SCORE_MAX: i32 = (1 << (TT_SCORE_BITS - 1)) - 1;
const TT_SCORE_MIN: i32 = -(1 << (TT_SCORE_BITS - 1));
const TT_DEPTH_SHIFT: u32 = 36;
const TT_FLAG_SHIFT: u32 = 34;
const TT_GENERATION_SHIFT: u32 = 26;

#[inline]
pub(crate) fn tt_pack(entry: &TTEntry, generation: u8) -> u64 {
    let score = entry.score.clamp(TT_SCORE_MIN, TT_SCORE_MAX);
    let score_bits = (score as u32 as u64) & TT_SCORE_MASK;
    let mv = entry.best_move & (TT_MOVE_MASK as u32);
    (score_bits << TT_SCORE_SHIFT)
        | ((entry.depth as u64 & 0x7F) << TT_DEPTH_SHIFT)
        | ((u64::from(entry.flag) & 0x03) << TT_FLAG_SHIFT)
        | (u64::from(generation) << TT_GENERATION_SHIFT)
        | if entry.in_check { TT_CHECK_MASK } else { 0 }
        | u64::from(mv)
}

#[inline]
pub(crate) fn tt_unpack(packed: u64) -> TTEntry {
    let raw_score = ((packed >> TT_SCORE_SHIFT) & TT_SCORE_MASK) as u32;
    // Sign-extend the 21-bit two's-complement field.
    let score = if raw_score & (1 << (TT_SCORE_BITS - 1)) != 0 {
        raw_score as i32 - (1 << TT_SCORE_BITS)
    } else {
        raw_score as i32
    };
    TTEntry {
        score,
        depth: ((packed >> TT_DEPTH_SHIFT) & 0x7F) as i8,
        flag: ((packed >> TT_FLAG_SHIFT) & 0x03) as u8,
        generation: ((packed >> TT_GENERATION_SHIFT) & 0xFF) as u8,
        best_move: (packed & TT_MOVE_MASK) as u32,
        in_check: (packed & TT_CHECK_MASK) != 0,
    }
}

/// Convert a root-relative mate score to the ply-independent value stored in
/// the TT. `terminal_score` returns `MATE_SCORE - ply`; adding the ply makes a
/// mate at this node equal to `MATE_SCORE`, so the same position reached by a
/// different path probes the same value. Non-mate scores are untouched.
#[inline]
pub(crate) fn score_to_tt(score: i32, ply: u32) -> i32 {
    if score >= MATE_SCORE - params::MATE_PLY_WINDOW {
        score + ply as i32
    } else if score <= -MATE_SCORE + params::MATE_PLY_WINDOW {
        score - ply as i32
    } else {
        score
    }
}

/// Inverse of [`score_to_tt`]: turn a stored mate score back into a score
/// relative to the current ply.
#[inline]
pub(crate) fn score_from_tt(score: i32, ply: u32) -> i32 {
    if score >= MATE_SCORE - params::MATE_PLY_WINDOW {
        score - ply as i32
    } else if score <= -MATE_SCORE + params::MATE_PLY_WINDOW {
        score + ply as i32
    } else {
        score
    }
}

impl Tt {
    /// Generation tag for entries stored right now: entries from older
    /// generations lose the replacement race, achieving aging without
    /// clearing the table.
    #[inline]
    pub fn generation(&self) -> u8 {
        (self.generation.load(Ordering::Relaxed) & 0xFF) as u8
    }

    /// Advance the generation counter (called at the start of a new search).
    pub fn new_generation(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    /// Configure the table size in MiB. Returns the size actually allocated
    /// (rounded down to a power-of-two bucket count). Safe to call at any time,
    /// including while a search is running: readers hold an `Arc` to whichever
    /// table was current when their lookup started.
    pub fn resize_mb(&self, mb: usize) -> usize {
        let table = Arc::new(TtStorage::with_mb(mb));
        let actual = table.actual_mb();
        {
            let mut guard = self
                .storage()
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *guard = table;
        }
        // Fresh table: nothing is worth keeping, and an aged generation would
        // make the very first stores look like ancient history.
        self.new_generation();
        actual
    }

    /// Current table size in MiB.
    pub fn size_mb(&self) -> usize {
        self.read_table().mb
    }

    /// Approximate occupancy in per mille (Stockfish's `hashfull`).
    /// Samples at most 4096 hash slots, so it is cheap enough to call on every
    /// completed iteration without scanning the whole 256 MiB table.
    pub(crate) fn hashfull(&self) -> u16 {
        let table = self.read_table();
        let slots = &table.slots;
        // Hash slots are every second slot in a bucket; stride by 2 to sample
        // only hash words (payload words can be non-zero after a torn write).
        let step = (slots.len() / 2 / 4096).max(1) * 2;
        let mut sampled = 0u32;
        let mut used = 0u32;
        let mut i = 0usize;
        while i < slots.len() && sampled < 4096 {
            if slots[i].load(Ordering::Relaxed) != 0 {
                used += 1;
            }
            sampled += 1;
            i += step;
        }
        if sampled == 0 {
            return 0;
        }
        ((used * 1000) / sampled) as u16
    }

    /// Clear every entry (new game / test isolation).
    pub fn clear(&self) {
        let table = self.read_table().clone();
        for slot in &table.slots {
            slot.store(0, Ordering::Relaxed);
        }
        self.new_generation();
    }

    /// Pin the current table and generation for one search.
    ///
    /// Probes and stores through the snapshot touch only the atomic slots: no
    /// `RwLock` acquisition on the hot path. A concurrent [`Tt::resize_mb`]
    /// swaps a new table under the write lock; in-flight snapshots keep the old
    /// `Arc` alive until they are dropped, so resizing stays race-free.
    pub(crate) fn snapshot(&self) -> TtSnapshot {
        TtSnapshot {
            storage: self.read_table().clone(),
            generation: self.generation(),
        }
    }

    /// One-off probe for tests (the search hot path uses a [`TtSnapshot`]).
    #[cfg(test)]
    pub fn probe(&self, hash: u64) -> Option<TTEntry> {
        self.snapshot().probe(hash)
    }

    /// One-off store for tests; see [`Tt::probe`].
    #[cfg(test)]
    pub fn store(&self, hash: u64, entry: TTEntry) {
        self.snapshot().store(hash, entry);
    }
}

/// A search-scoped, lock-free view of the transposition table.
///
/// The `Arc` pins one [`TtStorage`] for the whole search, so the `RwLock` is
/// taken exactly once (in [`Tt::snapshot`]) instead of on every probe/store.
/// The generation stays pinned with it because a search never changes
/// generation mid-run: a resize installs a fresh table *and* bumps it.
pub(crate) struct TtSnapshot {
    storage: Arc<TtStorage>,
    generation: u8,
}

impl TtSnapshot {
    /// Generation tag pinned when the snapshot was taken.
    #[inline]
    pub(crate) fn generation(&self) -> u8 {
        self.generation
    }

    pub(crate) fn probe(&self, hash: u64) -> Option<TTEntry> {
        let table: &TtStorage = &self.storage;
        let base = bucket_index(hash, table.buckets);
        let t: &[AtomicU64] = &table.slots;
        for i in 0..params::TT_BUCKET_WIDTH {
            let idx = base + i * 2;
            // ── Race-safe read ────────────────────────────────────────
            // Read hash with Acquire, snapshot the data, then RE-VERIFY the
            // hash: if it changed, the slot was overwritten mid-read and the
            // entry is treated as a miss.
            let stored = t[idx].load(Ordering::Acquire);
            if stored == 0 {
                // `store` always fills the first empty slot of a bucket and
                // entries are never deleted, so a zero here means the rest of
                // the bucket is empty too: stop instead of probing it.
                break;
            }
            if stored == hash {
                let entry = tt_unpack(t[idx + 1].load(Ordering::Acquire));
                if t[idx].load(Ordering::Relaxed) != stored {
                    continue; // slot overwritten mid-read — try next bucket slot
                }
                if entry.depth >= 0 {
                    return Some(entry);
                }
            }
        }
        None
    }

    pub(crate) fn store(&self, hash: u64, entry: TTEntry) {
        // The generation is pinned with the table, so a concurrent `resize_mb`
        // cannot make the replacement score compare across generations.
        let generation = self.generation;
        let table: &TtStorage = &self.storage;
        let base = bucket_index(hash, table.buckets);
        let t: &[AtomicU64] = &table.slots;
        let mut replace_idx = 0;
        let mut replace_score = i32::MAX;

        for i in 0..params::TT_BUCKET_WIDTH {
            let idx = base + i * 2;
            let old_hash = t[idx].load(Ordering::Relaxed);
            if old_hash == 0 {
                replace_idx = idx;
                break;
            }
            let old = tt_unpack(t[idx + 1].load(Ordering::Relaxed));
            let score =
                (i32::from(old.depth) << 16) - i32::from(generation.wrapping_sub(old.generation));
            if score < replace_score {
                replace_score = score;
                replace_idx = idx;
            }
        }

        // ── Race-safe write ─────────────────────────────────────────
        // Publish data BEFORE the hash, both with Release: a reader that
        // observes the hash (Acquire) is guaranteed to see at least this data
        // snapshot, never a torn mix of old and new entries.
        t[replace_idx + 1].store(tt_pack(&entry, generation), Ordering::Release);
        t[replace_idx].store(hash, Ordering::Release);
    }
}

impl Default for Tt {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tt_pack_unpack_roundtrip() {
        let entry = TTEntry {
            score: 1234,
            depth: 8,
            flag: 1,
            generation: 0, // ignored by tt_pack — the generation parameter wins
            best_move: 0x1234,
            in_check: true,
        };
        let out = tt_unpack(tt_pack(&entry, 7));
        assert_eq!(out.score, 1234);
        assert_eq!(out.depth, 8);
        assert_eq!(out.flag, 1);
        assert_eq!(out.generation, 7);
        assert_eq!(out.best_move, 0x1234);
        assert!(out.in_check);
        // Mate scores must survive the 21-bit field; the old 16-bit field
        // clamped them to ±32_000.
        let mut big = entry;
        big.score = MATE_SCORE;
        assert_eq!(tt_unpack(tt_pack(&big, 7)).score, MATE_SCORE);
        big.score = -MATE_SCORE;
        assert_eq!(tt_unpack(tt_pack(&big, 7)).score, -MATE_SCORE);
        // Values beyond the field still clamp to its representable range.
        big.score = TT_SCORE_MAX + 1;
        assert_eq!(tt_unpack(tt_pack(&big, 7)).score, TT_SCORE_MAX);
        big.score = TT_SCORE_MIN - 1;
        assert_eq!(tt_unpack(tt_pack(&big, 7)).score, TT_SCORE_MIN);
    }

    #[test]
    fn mate_scores_are_normalized_by_ply() {
        let mate_at_3 = MATE_SCORE - 3;
        let stored = score_to_tt(mate_at_3, 3);
        assert_eq!(stored, MATE_SCORE);
        assert_eq!(score_from_tt(stored, 7), MATE_SCORE - 7);

        let loss_at_3 = -MATE_SCORE + 3;
        let stored_loss = score_to_tt(loss_at_3, 3);
        assert_eq!(stored_loss, -MATE_SCORE);
        assert_eq!(score_from_tt(stored_loss, 7), -MATE_SCORE + 7);

        assert_eq!(score_to_tt(1234, 9), 1234);
        assert_eq!(score_from_tt(1234, 9), 1234);
    }

    #[test]
    fn resize_rounds_down_to_a_power_of_two_and_keeps_working() {
        let tt = Tt::new();
        let before = tt.size_mb();
        let actual = tt.resize_mb(8);
        assert!(
            (4..=8).contains(&actual),
            "8 MiB request rounded to {actual} MiB"
        );
        assert_eq!(tt.size_mb(), actual);
        // A store/probe round-trip must survive the resize.
        tt.store(
            0xDEAD_BEEF,
            TTEntry {
                score: 42,
                depth: 3,
                flag: 0,
                generation: 0,
                best_move: 7,
                in_check: false,
            },
        );
        let Some(hit) = tt.probe(0xDEAD_BEEF) else {
            panic!("entry must be found after resize");
        };
        assert_eq!(hit.score, 42);
        assert_eq!(hit.best_move, 7);
        tt.resize_mb(before);
        assert_eq!(tt.size_mb(), before);
    }

    #[ignore = "would allocate up to 4 GiB (TT_MAX_MB), causing SIGABRT on machines with little RAM"]
    #[test]
    fn resize_clamps_absurd_requests() {
        let tt = Tt::new();
        let before = tt.size_mb();
        tt.resize_mb(0); // clamped up to the minimum
        assert!(tt.size_mb() >= params::TT_MIN_MB);
        tt.resize_mb(usize::MAX / 2); // clamped down to the maximum
        assert!(tt.size_mb() <= params::TT_MAX_MB);
        tt.resize_mb(before);
        assert_eq!(tt.size_mb(), before);
    }
}
