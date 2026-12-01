#!/usr/bin/env python3
"""deploy/tk_buildcache.py — report Cargo target growth and stale artifacts.

Read-only: never deletes anything. Use the numbers to decide between
`cargo clean`, `cargo clean -p <crate>` or a bigger cache disk.

    python3 deploy/tk_buildcache.py
    python3 deploy/tk_buildcache.py --stale-days 14 --max-gb 40
"""
import argparse
import json
import os
import sys
import time
from pathlib import Path


def human(value):
    for unit in ("B", "KiB", "MiB", "GiB", "TiB"):
        if abs(value) < 1024 or unit == "TiB":
            return f"{value:.1f} {unit}" if unit != "B" else f"{int(value)} B"
        value /= 1024
    return f"{value:.1f} TiB"


def tree_size(path):
    total = files = 0
    try:
        for root, _dirs, names in os.walk(path, followlinks=False):
            for name in names:
                try:
                    total += os.stat(os.path.join(root, name), follow_symlinks=False).st_size
                    files += 1
                except OSError:
                    continue
    except OSError:
        pass
    return total, files


def main():
    parser = argparse.ArgumentParser(description="Report Cargo target cache usage.")
    parser.add_argument("--target", default="target", help="target directory (default target)")
    parser.add_argument("--stale-days", type=int, default=30,
                        help="age that marks an artifact stale (default 30)")
    parser.add_argument("--top", type=int, default=8,
                        help="largest subdirectories shown (default 8)")
    parser.add_argument("--max-gb", type=float, default=0.0,
                        help="fail when the target exceeds this size (0 = no limit)")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    target = Path(args.target)
    if not target.is_dir():
        print(f"⚠ no target directory: {target}")
        return 0
    cutoff = time.time() - args.stale_days * 86400
    total = files = stale_bytes = stale_files = 0
    for root, _dirs, names in os.walk(target, followlinks=False):
        for name in names:
            path = os.path.join(root, name)
            try:
                stat = os.stat(path, follow_symlinks=False)
            except OSError:
                continue
            total += stat.st_size
            files += 1
            if stat.st_mtime < cutoff:
                stale_bytes += stat.st_size
                stale_files += 1

    children = []
    for entry in os.scandir(target):
        try:
            size, _count = tree_size(entry.path) if entry.is_dir(follow_symlinks=False) else (entry.stat().st_size, 1)
        except OSError:
            continue
        children.append((size, entry.name))
    children.sort(reverse=True)
    children = children[: args.top]

    total_gb = total / 1e9
    report = {
        "target": str(target),
        "bytes": total,
        "files": files,
        "stale_bytes": stale_bytes,
        "stale_files": stale_files,
        "stale_days": args.stale_days,
        "children": [{"name": name, "bytes": size} for size, name in children],
        "max_gb": args.max_gb,
        "ok": args.max_gb <= 0 or total_gb <= args.max_gb,
    }
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(f"target: {target}")
        print(f"size: {human(total)} in {files} files")
        print(f"stale: {human(stale_bytes)} in {stale_files} files "
              f"(older than {args.stale_days} days)")
        if children:
            print("largest directories:")
            for size, name in children:
                print(f"  {human(size):>10}  {name}")
        if args.max_gb > 0:
            print(f"limit: {args.max_gb} GB -> {'ok' if report['ok'] else 'OVER LIMIT'}")
    if not report["ok"]:
        print("✗ BUILD CACHE: OVER LIMIT", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ BUILD CACHE: OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
