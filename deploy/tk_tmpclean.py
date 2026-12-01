#!/usr/bin/env python3
"""deploy/tk_tmpclean.py — remove stale editor/temp files safely.

Dry-run by default. Only files matching temp patterns and older than the
cutoff are considered; source and data files are never touched.

    python3 deploy/tk_tmpclean.py data models
    python3 deploy/tk_tmpclean.py . --older-than-days 14 --apply
"""
import argparse
import fnmatch
import json
import os
import sys
import time
from pathlib import Path

DEFAULT_PATTERNS = ("*.tmp", "*.temp", "*.partial", "*.swp", "*.bak", "*~", ".DS_Store")
DEFAULT_EXCLUDES = ".git,target,node_modules,__pycache__,web/dist"


def matches(name, patterns):
    return any(fnmatch.fnmatch(name, pattern) for pattern in patterns)


def excluded(relative, name, excludes):
    return name in excludes or relative in excludes


def main():
    parser = argparse.ArgumentParser(description="Remove stale temporary files.")
    parser.add_argument("roots", nargs="*", default=["."],
                        help="directories to scan (default .)")
    parser.add_argument("--older-than-days", type=int, default=7,
                        help="minimum age in days (default 7)")
    parser.add_argument("--patterns", default=",".join(DEFAULT_PATTERNS),
                        help="comma-separated filename globs")
    parser.add_argument("--exclude", default=DEFAULT_EXCLUDES,
                        help="comma-separated directory names/paths to skip")
    parser.add_argument("--apply", action="store_true",
                        help="delete matches (default: dry run)")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--max-report", type=int, default=50,
                        help="files listed (default 50)")
    args = parser.parse_args()

    patterns = [item.strip() for item in args.patterns.split(",") if item.strip()]
    excludes = {item.strip() for item in args.exclude.split(",") if item.strip()}
    cutoff = time.time() - args.older_than_days * 86400
    matches_found = []
    errors = []

    for raw in args.roots:
        root = Path(raw)
        if not root.is_dir():
            print(f"✗ not a directory: {root}", file=sys.stderr)
            errors.append(str(root))
            continue
        for current, dirs, files in os.walk(root, followlinks=False):
            relative_dir = os.path.relpath(current, root)
            dirs[:] = [
                name for name in dirs
                if not excluded(os.path.join(relative_dir, name), name, excludes)
            ]
            for name in files:
                relative = os.path.join(relative_dir, name)
                if excluded(relative, name, excludes) or not matches(name, patterns):
                    continue
                path = Path(current) / name
                try:
                    stat = path.stat()
                except OSError as exc:
                    errors.append(f"{path}: {exc}")
                    continue
                if stat.st_mtime < cutoff:
                    matches_found.append({
                        "path": str(path),
                        "bytes": stat.st_size,
                        "age_days": round((time.time() - stat.st_mtime) / 86400, 1),
                    })

    if args.apply:
        for item in matches_found:
            try:
                Path(item["path"]).unlink()
            except OSError as exc:
                errors.append(f"{item['path']}: {exc}")

    total_bytes = sum(item["bytes"] for item in matches_found)
    report = {
        "matches": len(matches_found),
        "bytes": total_bytes,
        "applied": args.apply,
        "older_than_days": args.older_than_days,
        "files": matches_found,
        "errors": errors,
    }
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in matches_found[: args.max_report]:
            print(f"  {item['age_days']:>6} d  {item['bytes']:>10} B  {item['path']}")
        if len(matches_found) > args.max_report:
            print(f"  … {len(matches_found) - args.max_report} more")
        verb = "removed" if args.apply else "would remove"
        print(f"{verb}: {len(matches_found)} files, {total_bytes} bytes")
        if not args.apply:
            print("(dry run — pass --apply to delete)")
    if errors:
        print(f"✗ {len(errors)} error(s)", file=sys.stderr)
        return 1
    if args.apply and matches_found:
        print(f"✓ TMP CLEAN: removed {len(matches_found)} file(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
