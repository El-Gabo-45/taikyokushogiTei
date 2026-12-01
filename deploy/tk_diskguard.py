#!/usr/bin/env python3
"""deploy/tk_diskguard.py — fail fast when a data disk is nearly full.

    python3 deploy/tk_diskguard.py . data models --min-free-gb 10
    python3 deploy/tk_diskguard.py . --sizes 5

Exit code is non-zero when any path is missing or below the free-space
threshold. `--sizes N` also prints the N largest immediate children.
"""
import argparse
import json
import os
import shutil
import sys
from pathlib import Path


def human(value):
    for unit in ("B", "KiB", "MiB", "GiB", "TiB"):
        if abs(value) < 1024 or unit == "TiB":
            return f"{value:.1f} {unit}" if unit != "B" else f"{int(value)} B"
        value /= 1024
    return f"{value:.1f} TiB"


def tree_size(path):
    total = 0
    try:
        for root, _dirs, files in os.walk(path, followlinks=False):
            for name in files:
                try:
                    total += os.stat(os.path.join(root, name), follow_symlinks=False).st_size
                except OSError:
                    continue
    except OSError:
        return total
    return total


def largest_children(path, count):
    children = []
    try:
        entries = list(os.scandir(path))
    except OSError:
        return children
    for entry in entries:
        try:
            size = tree_size(entry.path) if entry.is_dir(follow_symlinks=False) else entry.stat().st_size
        except OSError:
            continue
        children.append((size, entry.name))
    children.sort(reverse=True)
    return children[:count]


def main():
    parser = argparse.ArgumentParser(description="Check free disk space.")
    parser.add_argument("paths", nargs="*", default=["."],
                        help="paths to check (default .)")
    parser.add_argument("--min-free-gb", type=float, default=5.0,
                        help="minimum free GiB per path (default 5)")
    parser.add_argument("--sizes", type=int, default=0, metavar="N",
                        help="also show the N largest children of the first path")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    rows = []
    failed = False
    for raw in args.paths:
        path = Path(raw)
        if not path.exists():
            print(f"✗ missing: {path}", file=sys.stderr)
            failed = True
            continue
        usage = shutil.disk_usage(path)
        free_gb = usage.free / 1e9
        rows.append({
            "path": str(path),
            "total_gb": round(usage.total / 1e9, 1),
            "used_gb": round(usage.used / 1e9, 1),
            "free_gb": round(free_gb, 1),
            "ok": free_gb >= args.min_free_gb,
        })
        if free_gb < args.min_free_gb:
            failed = True

    sizes = largest_children(args.paths[0], args.sizes) if args.sizes > 0 else []
    if args.json:
        print(json.dumps({"paths": rows, "largest": sizes,
                          "min_free_gb": args.min_free_gb}, indent=2))
    else:
        for row in rows:
            flag = "✓" if row["ok"] else "✗"
            print(f"{flag} {row['path']}: {row['free_gb']} GB free "
                  f"(min {args.min_free_gb} GB)")
        if sizes:
            print(f"largest children of {args.paths[0]}:")
            for size, name in sizes:
                print(f"  {human(size):>10}  {name}")
    if failed:
        print("✗ DISK GUARD: FAIL", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ DISK GUARD: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
