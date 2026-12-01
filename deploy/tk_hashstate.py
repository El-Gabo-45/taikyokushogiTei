#!/usr/bin/env python3
"""deploy/tk_hashstate.py — reproducible content hash of a file tree.

Hashes sorted relative paths and file contents into one digest, so two
checkouts or data trees can be compared without trusting timestamps. Symlinks
are hashed by their target string.

    python3 deploy/tk_hashstate.py . --ignore .git,target,node_modules
    python3 deploy/tk_hashstate.py data/derived --json
    python3 deploy/tk_hashstate.py src --write STATE.sha256

Exit code is 0 whenever the tree could be read. With `--expect HASH` it
becomes a gate: exit 1 when the computed digest differs.
"""
import argparse
import fnmatch
import hashlib
import json
import os
import sys
from pathlib import Path


def hash_file(path, algorithm):
    digest = hashlib.new(algorithm)
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def walk(root, ignores, algorithm):
    root = Path(root)
    entries = []
    if root.is_file() or root.is_symlink():
        entries.append((".", root))
        return entries
    for current, dirs, files in os.walk(root, followlinks=False):
        relative_dir = os.path.relpath(current, root)
        dirs[:] = sorted(
            name for name in dirs
            if not any(fnmatch.fnmatch(name, pattern) for pattern in ignores)
            and not any(
                fnmatch.fnmatch(os.path.join(relative_dir, name), pattern)
                for pattern in ignores
            )
        )
        for name in sorted(files):
            relative = os.path.normpath(os.path.join(relative_dir, name)).replace(os.sep, "/")
            if any(fnmatch.fnmatch(relative, pattern) or fnmatch.fnmatch(name, pattern)
                   for pattern in ignores):
                continue
            entries.append((relative, Path(current) / name))
    return sorted(entries, key=lambda item: item[0])


def digest_tree(entries, algorithm):
    state = hashlib.new(algorithm)
    total_bytes = 0
    for relative, path in entries:
        if path.is_symlink():
            payload = "symlink:" + os.readlink(path)
            state.update(f"{relative}\0{payload}\0".encode("utf-8"))
        else:
            file_digest = hash_file(path, algorithm)
            size = path.stat().st_size
            total_bytes += size
            state.update(f"{relative}\0{file_digest}\0".encode("utf-8"))
    return state.hexdigest(), total_bytes


def main():
    parser = argparse.ArgumentParser(description="Hash a file tree reproducibly.")
    parser.add_argument("paths", nargs="*", default=["."],
                        help="roots to hash (default .)")
    parser.add_argument("--ignore", default=".git,target,node_modules,__pycache__,web/dist",
                        help="comma-separated glob patterns to skip")
    parser.add_argument("--algorithm", default="sha256",
                        choices=("sha256", "sha1", "md5"),
                        help="hash algorithm (default sha256)")
    parser.add_argument("--expect", default="",
                        help="exit 1 unless the digest matches this value")
    parser.add_argument("--write", default="",
                        help="also write the digest to this file")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    ignores = [item.strip() for item in args.ignore.split(",") if item.strip()]
    results = []
    combined = hashlib.new(args.algorithm)
    total_files = total_bytes = 0

    for raw in args.paths:
        root = Path(raw)
        if not root.exists():
            print(f"✗ missing path: {root}", file=sys.stderr)
            return 1
        entries = walk(root, ignores, args.algorithm)
        digest, size = digest_tree(entries, args.algorithm)
        results.append({"path": str(root), "files": len(entries),
                        "bytes": size, "digest": digest})
        combined.update(f"{root}\0{digest}\0".encode("utf-8"))
        total_files += len(entries)
        total_bytes += size

    tree_digest = combined.hexdigest()
    report = {"algorithm": args.algorithm, "digest": tree_digest,
              "files": total_files, "bytes": total_bytes, "roots": results}
    if args.write:
        Path(args.write).write_text(
            f"{tree_digest}  {' '.join(args.paths)}\n", encoding="utf-8")
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in results:
            print(f"  {item['digest']}  {item['path']} "
                  f"({item['files']} files, {item['bytes']} bytes)")
        print(f"tree {args.algorithm}: {tree_digest}")
        print(f"files: {total_files} | bytes: {total_bytes}")
    if args.expect and not tree_digest.startswith(args.expect):
        print(f"✗ HASH MISMATCH: expected {args.expect}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
