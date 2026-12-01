#!/usr/bin/env python3
"""deploy/tk_jsonsplit.py — create leakage-free JSONL train/val/test splits.

Rows are assigned by a stable hash of a group key (normally `game_id`), so
all positions from one game land in exactly one split. Re-running with the
same seed and ratios reproduces the same split.

    python3 deploy/tk_jsonsplit.py data/derived/positions --out data/split \
        --group-key game_id --ratios 0.8,0.1,0.1
"""
import argparse
import hashlib
import json
import sys
from pathlib import Path

SPLITS = ("train", "val", "test")


def collect_files(paths):
    files = []
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            files.extend(sorted(path.rglob("*.jsonl")))
        else:
            files.append(path)
    return files


def parse_ratios(text):
    try:
        ratios = [float(part) for part in text.split(",")]
    except ValueError:
        raise SystemExit(
            "✗ ratios must be three comma-separated numbers"
        ) from None
    if len(ratios) != len(SPLITS):
        raise SystemExit("✗ ratios must have three values: train,val,test")
    if any(value < 0 for value in ratios):
        raise SystemExit("✗ ratios cannot be negative")
    total = sum(ratios)
    if total <= 0:
        raise SystemExit("✗ ratios must sum to a positive value")
    return [value / total for value in ratios]


def split_for(group, seed, ratios):
    digest = hashlib.sha256(f"{seed}:{group}".encode()).digest()
    point = int.from_bytes(digest[:8], "big") / float(1 << 64)
    start = 0.0
    for name, share in zip(SPLITS, ratios, strict=True):
        start += share
        if point < start:
            return name
    return SPLITS[-1]


def main():
    parser = argparse.ArgumentParser(description="Split JSONL data without group leakage.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--out", required=True, help="output directory")
    parser.add_argument("--group-key", default="game_id",
                        help="field that must stay within one split (default game_id)")
    parser.add_argument("--ratios", default="0.8,0.1,0.1",
                        help="train,val,test ratios (default 0.8,0.1,0.1)")
    parser.add_argument("--seed", type=int, default=1, help="hash seed (default 1)")
    parser.add_argument("--row-groups", action="store_true",
                        help="allow rows without the group key (each row is a group)")
    parser.add_argument("--force", action="store_true",
                        help="overwrite existing split files")
    args = parser.parse_args()

    ratios = parse_ratios(args.ratios)
    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1

    out_dir = Path(args.out)
    targets = {name: out_dir / f"{name}.jsonl" for name in SPLITS}
    existing = [str(path) for path in targets.values() if path.exists()]
    if existing and not args.force:
        print("✗ output already exists (pass --force): " + ", ".join(existing),
              file=sys.stderr)
        return 1
    out_dir.mkdir(parents=True, exist_ok=True)

    handles = {name: targets[name].open("w", encoding="utf-8") for name in SPLITS}
    counts = {name: 0 for name in SPLITS}
    missing_groups = 0
    try:
        for path in files:
            if not path.is_file():
                print(f"✗ not a file: {path}", file=sys.stderr)
                return 1
            with path.open(encoding="utf-8") as handle:
                for lineno, line in enumerate(handle, 1):
                    text = line.strip()
                    if not text:
                        continue
                    try:
                        record = json.loads(text)
                    except json.JSONDecodeError as exc:
                        print(f"✗ {path}:{lineno}: invalid JSON: {exc.msg}",
                              file=sys.stderr)
                        return 1
                    if not isinstance(record, dict):
                        print(f"✗ {path}:{lineno}: expected a JSON object",
                              file=sys.stderr)
                        return 1
                    group = record.get(args.group_key)
                    if group is None:
                        missing_groups += 1
                        if not args.row_groups:
                            print(f"✗ {path}:{lineno}: missing group key "
                                  f"{args.group_key!r} (or pass --row-groups)",
                                  file=sys.stderr)
                            return 1
                        group = f"{path}:{lineno}"
                    name = split_for(str(group), args.seed, ratios)
                    handles[name].write(text + "\n")
                    counts[name] += 1
    finally:
        for handle in handles.values():
            handle.close()

    total = sum(counts.values())
    if total == 0:
        print("✗ no rows found", file=sys.stderr)
        return 1
    if missing_groups:
        print(f"⚠ {missing_groups} row(s) had no group key; treated as row groups")
    for name in SPLITS:
        share = 100.0 * counts[name] / total
        print(f"  {name:<5} {counts[name]:>8} rows  {share:5.1f}%  -> {targets[name]}")
    print(f"✓ split {total} rows (seed {args.seed}); no group crosses splits")
    return 0


if __name__ == "__main__":
    sys.exit(main())
