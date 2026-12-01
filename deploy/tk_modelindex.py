#!/usr/bin/env python3
"""deploy/tk_modelindex.py — inventory model/network files.

Scans directories for model artifacts, records size, mtime and SHA-256, and
optionally writes a JSON index for comparisons or release notes.

    python3 deploy/tk_modelindex.py models
    python3 deploy/tk_modelindex.py models data/artifacts --out models/index.json
    python3 deploy/tk_modelindex.py . --extensions .tkn,.nnue --json
"""
import argparse
import hashlib
import json
import os
import sys
from datetime import datetime, timezone
from pathlib import Path


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def collect(paths, extensions, ignores):
    files = []
    seen = set()
    for raw in paths:
        root = Path(raw)
        if not root.exists():
            raise SystemExit(f"✗ missing path: {root}")
        candidates = [root] if root.is_file() else sorted(root.rglob("*"))
        for path in candidates:
            if not path.is_file() or path.is_symlink():
                continue
            if path.suffix.lower() not in extensions:
                continue
            if any(part in ignores for part in path.parts):
                continue
            resolved = path.resolve()
            if resolved in seen:
                continue
            seen.add(resolved)
            files.append(path)
    return sorted(files, key=lambda item: str(item))


def main():
    parser = argparse.ArgumentParser(description="Index model files.")
    parser.add_argument("paths", nargs="*", default=["models"],
                        help="files or directories (default models)")
    parser.add_argument("--extensions", default=".tkn,.bin,.nnue,.onnx",
                        help="comma-separated extensions (default .tkn,.bin,.nnue,.onnx)")
    parser.add_argument("--ignore", default=".git,target,node_modules",
                        help="comma-separated directory names to skip")
    parser.add_argument("--out", default="", help="write the index JSON here")
    parser.add_argument("--json", action="store_true", help="print JSON")
    args = parser.parse_args()

    extensions = {
        ext.strip().lower() if ext.strip().startswith(".") else "." + ext.strip().lower()
        for ext in args.extensions.split(",") if ext.strip()
    }
    ignores = {item.strip() for item in args.ignore.split(",") if item.strip()}
    files = collect(args.paths, extensions, ignores)
    if not files:
        print("✗ no model files found", file=sys.stderr)
        return 1

    rows = []
    total = 0
    for path in files:
        stat = path.stat()
        total += stat.st_size
        rows.append({
            "path": str(path),
            "bytes": stat.st_size,
            "modified": datetime.fromtimestamp(stat.st_mtime, timezone.utc)
                        .isoformat(timespec="seconds"),
            "sha256": sha256_file(path),
        })

    index = {"generated": datetime.now(timezone.utc).isoformat(timespec="seconds"),
             "count": len(rows), "bytes": total, "models": rows}
    payload = json.dumps(index, indent=2, sort_keys=False)
    if args.out:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(payload + "\n", encoding="utf-8")
    print(payload if args.json else "")
    if not args.json:
        for row in rows:
            print(f"  {row['bytes']:>12} B  {row['sha256'][:12]}  {row['path']}")
        print(f"models: {len(rows)} | bytes: {total}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
