#!/usr/bin/env python3
"""deploy/tk_jsonsample.py — deterministic JSONL sampling.

Useful for quick experiments and reproducible smoke sets: the same seed and
input always produce the same output.

    python3 deploy/tk_jsonsample.py data/positions --out sample.jsonl --count 5000
    python3 deploy/tk_jsonsample.py labels.jsonl --out mini.jsonl --fraction 0.1
"""
import argparse
import hashlib
import random
import sys
from pathlib import Path


def collect_files(paths):
    files = []
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            files.extend(sorted(path.rglob("*.jsonl")))
        else:
            files.append(path)
    return files


def iter_lines(files):
    for path in files:
        if not path.is_file():
            raise SystemExit(f"✗ not a file: {path}")
        with path.open(encoding="utf-8") as handle:
            for line in handle:
                text = line.strip()
                if text:
                    yield text


def sample_count(files, count, seed):
    rng = random.Random(seed)
    reservoir = []
    total = 0
    for text in iter_lines(files):
        total += 1
        if len(reservoir) < count:
            reservoir.append((total, text))
        else:
            slot = rng.randrange(total)
            if slot < count:
                reservoir[slot] = (total, text)
    reservoir.sort(key=lambda item: item[0])
    return [text for _index, text in reservoir], total


def sample_fraction(files, fraction, seed):
    selected = []
    total = 0
    for index, text in enumerate(iter_lines(files), 1):
        total += 1
        digest = hashlib.sha256(f"{seed}:{index}:{text}".encode("utf-8")).digest()
        point = int.from_bytes(digest[:8], "big") / float(1 << 64)
        if point < fraction:
            selected.append(text)
    return selected, total


def main():
    parser = argparse.ArgumentParser(description="Deterministically sample JSONL rows.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--out", required=True, help="output JSONL file")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--count", type=int, help="number of rows to keep")
    group.add_argument("--fraction", type=float, help="fraction of rows to keep (0..1)")
    parser.add_argument("--seed", type=int, default=1, help="sampling seed (default 1)")
    parser.add_argument("--force", action="store_true", help="overwrite --out")
    args = parser.parse_args()

    if args.count is not None and args.count < 1:
        parser.error("--count must be at least 1")
    if args.fraction is not None and not 0 < args.fraction <= 1:
        parser.error("--fraction must be in (0, 1]")
    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1
    out = Path(args.out)
    if out.exists() and not args.force:
        print(f"✗ output exists (pass --force): {out}", file=sys.stderr)
        return 1
    out.parent.mkdir(parents=True, exist_ok=True)

    if args.count is not None:
        rows, total = sample_count(files, args.count, args.seed)
        if total > args.count:
            print(f"⚠ only {total} rows available; kept all")
    else:
        rows, total = sample_fraction(files, args.fraction, args.seed)
    with out.open("w", encoding="utf-8") as sink:
        for text in rows:
            sink.write(text + "\n")
    share = 100.0 * len(rows) / total if total else 0.0
    print(f"read: {total} | kept: {len(rows)} ({share:.1f}%) -> {out}")
    if not rows:
        print("✗ sample is empty", file=sys.stderr)
        return 1
    print(f"✓ deterministic sample written (seed {args.seed})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
