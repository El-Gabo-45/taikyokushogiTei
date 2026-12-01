#!/usr/bin/env python3
"""deploy/tk_jsonmerge.py — merge JSONL shards with optional deduplication.

    python3 deploy/tk_jsonmerge.py data/shards --out data/positions.jsonl
    python3 deploy/tk_jsonmerge.py a.jsonl b.jsonl --out all.jsonl --dedupe line
    python3 deploy/tk_jsonmerge.py a.jsonl b.jsonl --out all.jsonl \
        --dedupe field --field position_id --skip-invalid
"""
import argparse
import hashlib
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


def dedupe_key(record, text, mode, field):
    if mode == "line":
        return hashlib.sha256(text.encode("utf-8")).hexdigest()
    if mode == "field":
        return json.dumps(record[field], sort_keys=True, separators=(",", ":"))
    return None


def main():
    parser = argparse.ArgumentParser(description="Merge JSONL files.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--out", required=True, help="output JSONL file")
    parser.add_argument("--dedupe", choices=("none", "line", "field"), default="none",
                        help="deduplicate whole lines or one field (default none)")
    parser.add_argument("--field", default="",
                        help="field used by --dedupe field")
    parser.add_argument("--skip-invalid", action="store_true",
                        help="skip malformed rows instead of aborting")
    args = parser.parse_args()

    if args.dedupe == "field" and not args.field:
        parser.error("--dedupe field requires --field")
    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1

    out = Path(args.out)
    if out.exists() and out.is_dir():
        print(f"✗ output is a directory: {out}", file=sys.stderr)
        return 1
    out.parent.mkdir(parents=True, exist_ok=True)
    out_resolved = out.resolve()
    seen = set()
    read = written = duplicates = invalid = 0

    with out.open("w", encoding="utf-8") as sink:
        for path in files:
            if not path.is_file():
                print(f"✗ not a file: {path}", file=sys.stderr)
                invalid += 1
                if not args.skip_invalid:
                    return 1
                continue
            if path.resolve() == out_resolved:
                continue
            with path.open(encoding="utf-8") as handle:
                for lineno, line in enumerate(handle, 1):
                    text = line.strip()
                    if not text:
                        continue
                    read += 1
                    try:
                        record = json.loads(text)
                    except json.JSONDecodeError as exc:
                        invalid += 1
                        print(f"✗ {path}:{lineno}: invalid JSON: {exc.msg}",
                              file=sys.stderr)
                        if not args.skip_invalid:
                            return 1
                        continue
                    if not isinstance(record, dict):
                        invalid += 1
                        print(f"✗ {path}:{lineno}: expected a JSON object",
                              file=sys.stderr)
                        if not args.skip_invalid:
                            return 1
                        continue
                    if args.dedupe == "field" and args.field not in record:
                        invalid += 1
                        print(f"✗ {path}:{lineno}: missing dedupe field {args.field!r}",
                              file=sys.stderr)
                        if not args.skip_invalid:
                            return 1
                        continue
                    key = dedupe_key(record, text, args.dedupe, args.field)
                    if key is not None:
                        if key in seen:
                            duplicates += 1
                            continue
                        seen.add(key)
                    sink.write(text + "\n")
                    written += 1

    print(f"files: {len(files)} | read: {read} | written: {written}")
    print(f"duplicates skipped: {duplicates} | invalid: {invalid}")
    if written == 0:
        print("✗ no rows written", file=sys.stderr)
        return 1
    print(f"✓ merged into {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
