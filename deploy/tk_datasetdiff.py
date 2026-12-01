#!/usr/bin/env python3
"""deploy/tk_datasetdiff.py — compare two data trees by relative path/content.

    python3 deploy/tk_datasetdiff.py data/split_a data/split_b
    python3 deploy/tk_datasetdiff.py old new --fail-on-diff --fast --ignore '*.log'

By default files are compared by SHA-256; `--fast` compares only sizes.
Exit code is 0 unless `--fail-on-diff` is given and differences were found.
"""
import argparse
import fnmatch
import hashlib
import json
import sys
from pathlib import Path


def sha256_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def scan(root, fast, ignores):
    root = Path(root)
    if not root.is_dir():
        raise SystemExit(f"✗ not a directory: {root}")
    result = {}
    for path in sorted(root.rglob("*")):
        if not path.is_file():
            continue
        relative = path.relative_to(root).as_posix()
        if any(fnmatch.fnmatch(relative, pattern) for pattern in ignores):
            continue
        stat = path.stat()
        result[relative] = {
            "size": stat.st_size,
            "sha256": None if fast else sha256_file(path),
        }
    return result


def same(left, right):
    if left["size"] != right["size"]:
        return False
    if left["sha256"] is not None and right["sha256"] is not None:
        return left["sha256"] == right["sha256"]
    return True


def main():
    parser = argparse.ArgumentParser(description="Compare two data trees.")
    parser.add_argument("left", help="baseline directory")
    parser.add_argument("right", help="candidate directory")
    parser.add_argument("--fast", action="store_true", help="compare sizes only")
    parser.add_argument("--ignore", default="",
                        help="comma-separated glob patterns to skip")
    parser.add_argument("--fail-on-diff", action="store_true",
                        help="exit 1 when the trees differ")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--max-report", type=int, default=20,
                        help="paths shown per category (default 20)")
    args = parser.parse_args()

    ignores = [item.strip() for item in args.ignore.split(",") if item.strip()]
    left = scan(args.left, args.fast, ignores)
    right = scan(args.right, args.fast, ignores)
    added = sorted(set(right) - set(left))
    removed = sorted(set(left) - set(right))
    changed = sorted(
        name for name in set(left) & set(right) if not same(left[name], right[name])
    )
    diff_count = len(added) + len(removed) + len(changed)

    if args.json:
        print(json.dumps(
            {"added": added, "removed": removed, "changed": changed,
             "left_files": len(left), "right_files": len(right)},
            indent=2, sort_keys=True,
        ))
    else:
        print(f"left:  {args.left} ({len(left)} files)")
        print(f"right: {args.right} ({len(right)} files)")
        for label, names in (("added", added), ("removed", removed), ("changed", changed)):
            print(f"{label}: {len(names)}")
            for name in names[: args.max_report]:
                print(f"  {name}")
            if len(names) > args.max_report:
                print(f"  … {len(names) - args.max_report} more")
        print("✓ trees are identical" if not diff_count else f"✗ {diff_count} difference(s)")

    if args.fail_on_diff and diff_count:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
