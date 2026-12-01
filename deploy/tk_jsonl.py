#!/usr/bin/env python3
"""deploy/tk_jsonl.py — validate JSONL datasets before training.

Every non-blank line must parse as a JSON object; `--keys` additionally
requires named fields. Bad lines are reported with their line number and the
tool exits non-zero, so it can be used as a training-data gate.

    python3 deploy/tk_jsonl.py data/derived/positions --keys score,stm
    python3 deploy/tk_jsonl.py data/derived/labels.jsonl --allow-empty
"""
import argparse
import json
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


def validate(path, keys, max_errors):
    rows = blanks = 0
    errors = []
    with path.open(encoding="utf-8") as handle:
        for lineno, line in enumerate(handle, 1):
            text = line.strip()
            if not text:
                blanks += 1
                continue
            rows += 1
            try:
                record = json.loads(text)
            except json.JSONDecodeError as exc:
                errors.append((lineno, f"invalid JSON: {exc.msg}"))
                if len(errors) >= max_errors:
                    break
                continue
            if not isinstance(record, dict):
                errors.append((lineno, f"row is {type(record).__name__}, expected object"))
            else:
                missing = [key for key in keys if key not in record]
                if missing:
                    errors.append((lineno, "missing key(s): " + ", ".join(missing)))
            if len(errors) >= max_errors:
                break
    return rows, blanks, errors


def main():
    parser = argparse.ArgumentParser(description="Validate JSONL training data.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--keys", default="",
                        help="comma-separated fields every row must contain")
    parser.add_argument("--max-errors", type=int, default=20,
                        help="diagnostics shown per file (default 20)")
    parser.add_argument("--allow-empty", action="store_true",
                        help="accept files with zero non-blank rows")
    args = parser.parse_args()

    if args.max_errors < 1:
        parser.error("--max-errors must be at least 1")
    keys = [key.strip() for key in args.keys.split(",") if key.strip()]
    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1

    total_rows = total_bad = 0
    for path in files:
        if not path.is_file():
            print(f"✗ not a file: {path}", file=sys.stderr)
            total_bad += 1
            continue
        rows, blanks, errors = validate(path, keys, args.max_errors)
        total_rows += rows
        total_bad += len(errors)
        suffix = f", {blanks} blank" if blanks else ""
        print(f"{path}: {rows} rows{suffix}")
        for lineno, message in errors:
            print(f"  line {lineno}: {message}")
        if len(errors) >= args.max_errors:
            print(f"  (showing first {args.max_errors} errors)")

    if total_rows == 0 and not args.allow_empty:
        print("✗ no data rows found (pass --allow-empty to accept)", file=sys.stderr)
        return 1
    if total_bad:
        print(f"✗ {total_bad} bad row(s) in {len(files)} file(s)", file=sys.stderr)
        return 1
    print(f"✓ {total_rows} rows valid in {len(files)} file(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
