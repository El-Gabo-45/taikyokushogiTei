#!/usr/bin/env python3
"""deploy/tk_modelsprune.py — keep only the newest N model files.

Dry-run by default: prints what would be removed. Only regular files with
the chosen extensions are considered, and `--protect` globs (for example
`*champion*`) are never deleted.

    python3 deploy/tk_modelsprune.py models --keep 5
    python3 deploy/tk_modelsprune.py models --keep 3 --older-than-days 30 --apply
    python3 deploy/tk_modelsprune.py models --protect '*champion*' --json
"""
import argparse
import fnmatch
import json
import sys
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description="Prune old model files.")
    parser.add_argument("directory", nargs="?", default="models", help="model directory")
    parser.add_argument("--keep", type=int, default=5, help="keep newest N files")
    parser.add_argument("--older-than-days", type=int, default=0,
                        help="only remove files older than N days (0 = any)")
    parser.add_argument("--extensions", default=".tkn,.nnue,.onnx",
                        help="comma-separated extensions")
    parser.add_argument("--protect", action="append", default=[],
                        help="glob of files to never delete (repeatable)")
    parser.add_argument("--apply", action="store_true",
                        help="delete files (default: dry run)")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    if args.keep < 0:
        parser.error("--keep cannot be negative")
    extensions = {
        ext.strip().lower() if ext.strip().startswith(".") else "." + ext.strip().lower()
        for ext in args.extensions.split(",") if ext.strip()
    }
    root = Path(args.directory)
    if not root.is_dir():
        print(f"✗ not a directory: {root}", file=sys.stderr)
        return 1

    files = [
        path for path in root.rglob("*")
        if path.is_file() and not path.is_symlink()
        and path.suffix.lower() in extensions
    ]
    files.sort(key=lambda item: item.stat().st_mtime, reverse=True)
    protected = [path for path in files
                 if any(fnmatch.fnmatch(path.name, pat) for pat in args.protect)]
    protected_set = set(protected)
    keep_set = set(files[: args.keep]) | protected_set
    candidates = []
    cutoff = None
    if args.older_than_days > 0:
        cutoff = __import__("time").time() - args.older_than_days * 86400
    for path in files:
        if path in keep_set:
            continue
        stat = path.stat()
        if cutoff is not None and stat.st_mtime >= cutoff:
            continue
        candidates.append({"path": str(path), "bytes": stat.st_size})

    removed_bytes = 0
    errors = []
    if args.apply:
        for item in candidates:
            try:
                Path(item["path"]).unlink()
                removed_bytes += item["bytes"]
            except OSError as exc:
                errors.append(f"{item['path']}: {exc}")

    report = {
        "directory": str(root),
        "found": len(files),
        "protected": [str(path) for path in protected],
        "keep": args.keep,
        "candidates": candidates,
        "candidate_bytes": sum(item["bytes"] for item in candidates),
        "removed_bytes": removed_bytes,
        "applied": args.apply,
        "errors": errors,
    }
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in candidates:
            print(f"  {item['bytes']:>12} B  {item['path']}")
        verb = "removed" if args.apply else "would remove"
        print(f"{verb}: {len(candidates)} file(s), {report['candidate_bytes']} bytes")
        if not args.apply:
            print("(dry run — pass --apply to delete)")
    if errors:
        print(f"✗ {len(errors)} error(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
