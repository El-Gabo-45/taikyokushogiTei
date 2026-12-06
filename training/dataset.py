"""Reader for the "TKD1" training files written by `selfplay` (src/selfplay.rs).

Version 1 record:
  u8 stm | i8 result | i32 score | i32 classic_eval | u16 ply
  | u32 game_id | u16 n | n * (u16 square | u16 piece_type | color << 9)

Version 2 record (current writer):
  u8 stm | i8 result | i32 score | i32 classic_eval | u16 ply
  | u32 game_id | u16 best_from | u16 best_to | u8 best_promo
  | u8 best_capture | u64 position_hash | u16 n
  | n * (u16 square | u16 piece_type | color << 9)

Both versions share the 8-byte header `"TKD1" | u16 version | u16 reserved`.
Version 2 stores the searched move so tactical positions can be filtered
after generation without regenerating the dataset, and the Zobrist hash so
duplicate positions can be removed.

`result` and `score` are from the side to move's point of view; `score` is the
search score in the engine's internal units (pawn = 500), `classic_eval` the
hand-crafted evaluation of the same position.

`game_id` identifies the game the sample came from. Train/validation splits
must be done by game, not by individual position, to avoid leaking
correlated positions across the split.
"""

import glob
import os
import struct

import numpy as np

MAGIC = b"TKD1"
VERSION = 2
_REC1 = struct.Struct("<BbiiHIH")
_REC2 = struct.Struct("<BbiiHIHHBBQH")


class Data:
    """All samples as flat arrays; `off[i]:off[i+1]` slices the pieces of sample i."""

    def __init__(self, sq, pt, color, off, stm, result, score, classic, ply, game_id,
                 best_from, best_to, best_promo, best_capture, hash, has_move):
        self.sq, self.pt, self.color, self.off = sq, pt, color, off
        self.stm, self.result, self.score, self.classic, self.ply = stm, result, score, classic, ply
        self.game_id = game_id
        self.best_from, self.best_to = best_from, best_to
        self.best_promo, self.best_capture = best_promo, best_capture
        self.hash, self.has_move = hash, has_move

    def __len__(self):
        return len(self.stm)

    @property
    def npieces(self):
        return np.diff(self.off)

    def subset(self, mask_or_idx):
        idx = np.flatnonzero(mask_or_idx) if np.asarray(mask_or_idx).dtype == bool else np.asarray(mask_or_idx)
        lens = self.npieces[idx]
        off = np.concatenate([[0], np.cumsum(lens)])
        ent = gather_entries(self.off[idx], lens)
        return Data(self.sq[ent], self.pt[ent], self.color[ent], off,
                    self.stm[idx], self.result[idx], self.score[idx], self.classic[idx], self.ply[idx],
                    self.game_id[idx], self.best_from[idx], self.best_to[idx],
                    self.best_promo[idx], self.best_capture[idx], self.hash[idx],
                    self.has_move[idx])

    def dedup_mask(self):
        """Keep the first occurrence of every non-zero position hash.

        Version 1 files carry hash 0 for every sample and are left untouched:
        there is no key to deduplicate them by.
        """
        keep = np.zeros(len(self), dtype=bool)
        keep[self.hash == 0] = True
        nz = np.flatnonzero(self.hash != 0)
        if len(nz):
            _, first = np.unique(self.hash[nz], return_index=True)
            keep[nz[first]] = True
        return keep


def gather_entries(starts, lens):
    """Indices of the pieces of the samples with the given starts/lengths."""
    total = int(lens.sum())
    cum = np.concatenate([[0], np.cumsum(lens)[:-1]])
    return np.repeat(starts - cum, lens) + np.arange(total)


def read_file(path):
    with open(path, "rb") as f:
        buf = f.read()
    if len(buf) < 8 or buf[:4] != MAGIC:
        raise ValueError(f"{path}: not a TKD1 file")
    (version,) = struct.unpack_from("<H", buf, 4)
    if version not in (1, 2):
        raise ValueError(f"{path}: unsupported TKD1 version {version}")
    rec = _REC1 if version == 1 else _REC2
    pos, n = 8, 0
    recs, pieces = [], []
    while pos < len(buf):
        if version == 1:
            stm, res, score, classic, ply, game_id, npc = rec.unpack_from(buf, pos)
            best_from = best_to = -1
            best_promo = best_capture = 0
            pos_hash = 0
            has_move = 0
        else:
            (stm, res, score, classic, ply, game_id, best_from, best_to,
             best_promo, best_capture, pos_hash, npc) = rec.unpack_from(buf, pos)
            has_move = 1
        pos += rec.size
        if pos + 4 * npc > len(buf):
            raise ValueError(f"{path}: truncated record")
        recs.append((stm, res, score, classic, ply, game_id, best_from, best_to,
                     best_promo, best_capture, pos_hash, has_move, npc))
        pieces.append(np.frombuffer(buf, dtype="<u2", count=2 * npc, offset=pos).reshape(npc, 2))
        pos += 4 * npc
        n += 1
    return recs, pieces


def load(paths):
    """Load files or directories (samples_*.bin) into one `Data`.

    `game_id` is only unique inside one self-play output directory (each run
    reserves its own range there). When several generation directories are
    loaded together, their ids are remapped to disjoint ranges so the
    trainer's by-game split still separates whole games instead of mixing
    games from different generations that happen to share an id.
    """
    # Group by source directory so files sharded from the same self-play run
    # keep sharing one id range, while different runs get different ranges.
    groups = {}
    for p in paths:
        if os.path.isdir(p):
            key = os.path.abspath(p)
            files = sorted(glob.glob(os.path.join(p, "samples_*.bin")))
        else:
            key = os.path.dirname(os.path.abspath(p))
            files = [p]
        if files:
            groups.setdefault(key, []).extend(files)
    if not groups:
        raise FileNotFoundError("no samples_*.bin files found")

    recs, pieces = [], []
    next_base = 0
    for files in groups.values():
        group_recs, group_pieces = [], []
        max_id = -1
        for f in files:
            r, p = read_file(f)
            group_recs += r
            group_pieces += p
            if r:
                max_id = max(max_id, max(rec[5] for rec in r))
        base = next_base
        next_base = base + max_id + 1
        # game_id is field 5 of the fixed record prefix.
        recs += [rec[:5] + (base + rec[5],) + rec[6:] for rec in group_recs]
        pieces += group_pieces
    if not recs:
        raise ValueError("the files contain no samples")
    # The Zobrist hash is an unsigned 64-bit value and does not fit in the
    # signed meta array (about half of all hashes overflow int64). Keep it in
    # its own uint64 array.
    hashes = np.array([r[10] for r in recs], dtype=np.uint64)
    meta = np.array([r[:10] + r[11:] for r in recs], dtype=np.int64)
    lens = meta[:, 11]
    flat = np.concatenate(pieces)
    del pieces
    return Data(
        # Compact dtypes: a large dataset has tens of millions of pieces.
        sq=flat[:, 0].astype(np.int16),
        pt=(flat[:, 1] & 0x1FF).astype(np.int16),
        color=(flat[:, 1] >> 9).astype(np.int8),
        off=np.concatenate([[0], np.cumsum(lens)]),
        stm=meta[:, 0], result=meta[:, 1], score=meta[:, 2], classic=meta[:, 3],
        ply=meta[:, 4], game_id=meta[:, 5],
        best_from=meta[:, 6].astype(np.int32), best_to=meta[:, 7].astype(np.int32),
        best_promo=meta[:, 8].astype(np.int8), best_capture=meta[:, 9].astype(np.int8),
        hash=hashes, has_move=meta[:, 10].astype(bool),
    )
