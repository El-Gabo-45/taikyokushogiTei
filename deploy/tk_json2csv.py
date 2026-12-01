#!/usr/bin/env python3
"""deploy/tk_json2csv.py — export JSONL rows to a spreadsheet-friendly CSV.

    python3 deploy/tk_json2csv.py data/derived/positions --out positions.csv
    python3 deploy/tk_json2csv.py labels.jsonl --columns score,stm,game_id
    python3 deploy/tk_json2csv.py data --out all.csv --flatten

Nested lists/dicts are JSON-encoded by default so a row never becomes
"[[object Object]]"; pass --flatten to expand nested dicts into dotted
columns instead.
"""
import argparse
import csv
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


def iter_rows(files):
    for path in files:
        if not path.is_file():
            raise SystemExit(f"✗ not a file: {path}")
        with path.open(encoding="utf-8") as handle:
            for lineno, line in enumerate(handle, 1):
                text = line.strip()
                if not text:
                    continue
                try:
                    record = json.loads(text)
                except json.JSONDecodeError as exc:
                    raise SystemExit(
                        f"✗ {path}:{lineno}: invalid JSON: {exc.msg}"
                    ) from None
                if not isinstance(record, dict):
                    raise SystemExit(f"✗ {path}:{lineno}: expected a JSON object")
                yield record


def flatten(record, prefix=""):
    out = {}
    for key, value in record.items():
        name = f"{prefix}{key}"
        if isinstance(value, dict):
            out.update(flatten(value, prefix=f"{name}."))
        else:
            out[name] = value
    return out


def cell(value):
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (list, tuple, dict)):
        return json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    return value


def main():
    parser = argparse.ArgumentParser(description="Convert JSONL to CSV.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--out", required=True, help="output CSV file")
    parser.add_argument("--columns", default="",
                        help="comma-separated column order (default: discovery order)")
    parser.add_argument("--no-header", action="store_true", help="omit the header row")
    parser.add_argument("--delimiter", default=",",
                        help="field delimiter (default ',')")
    parser.add_argument("--flatten", action="store_true",
                        help="expand nested objects into dotted columns")
    args = parser.parse_args()

    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1

    rows = []
    columns = []
    seen = set()
    for record in iter_rows(files):
        flat = flatten(record) if args.flatten else record
        for key in flat:
            if key not in seen:
                seen.add(key)
                columns.append(key)
        rows.append(flat)
    if not rows:
        print("✗ no rows found", file=sys.stderr)
        return 1

    explicit = [name.strip() for name in args.columns.split(",") if name.strip()]
    if explicit:
        missing = [name for name in explicit if name not in seen]
        if missing:
            print("✗ unknown column(s): " + ", ".join(missing), file=sys.stderr)
            return 1
        columns = explicit

    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle, delimiter=args.delimiter)
        if not args.no_header:
            writer.writerow(columns)
        for record in rows:
            writer.writerow([cell(record.get(name)) for name in columns])

    print(f"✓ wrote {len(rows)} rows x {len(columns)} columns -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
