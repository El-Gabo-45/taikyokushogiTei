#!/usr/bin/env python3
"""deploy/tk_csv2jsonl.py — import a CSV sheet as JSONL records.

    python3 deploy/tk_csv2jsonl.py sheet.csv --out data/import.jsonl
    python3 deploy/tk_csv2jsonl.py sheet.csv --out rows.jsonl \
        --types score:float,ply:int,ok:bool
    python3 deploy/tk_csv2jsonl.py sheet.csv --out rows.jsonl --keep-empty

Cells are strings unless a `--types` entry converts them. Empty cells are
dropped from the record unless --keep-empty is given.
"""
import argparse
import csv
import json
import sys
from pathlib import Path

TYPES = {
    "int": lambda text: int(text),
    "float": lambda text: float(text),
    "bool": lambda text: text.strip().lower() in {"1", "true", "yes", "y"},
    "str": lambda text: text,
}


def parse_types(text):
    mapping = {}
    for part in text.split(","):
        part = part.strip()
        if not part:
            continue
        name, _, kind = part.partition(":")
        name = name.strip()
        kind = (kind or "str").strip()
        if not name:
            raise SystemExit("✗ --types entries need a column name")
        if kind not in TYPES:
            raise SystemExit(f"✗ unknown type {kind!r} (use {', '.join(TYPES)})")
        mapping[name] = kind
    return mapping


def convert(name, value, mapping):
    if name not in mapping:
        return value
    try:
        return TYPES[mapping[name]](value)
    except (TypeError, ValueError):
        raise SystemExit(
            f"✗ cannot convert {name}={value!r} to {mapping[name]}"
        ) from None


def main():
    parser = argparse.ArgumentParser(description="Convert CSV to JSONL.")
    parser.add_argument("source", help="input CSV file")
    parser.add_argument("--out", required=True, help="output JSONL file")
    parser.add_argument("--delimiter", default=",", help="field delimiter (default ',')")
    parser.add_argument("--types", default="", help="column:type conversions")
    parser.add_argument("--keep-empty", action="store_true",
                        help="keep empty cells as empty strings")
    parser.add_argument("--force", action="store_true", help="overwrite --out")
    args = parser.parse_args()

    source = Path(args.source)
    if not source.is_file():
        print(f"✗ not a file: {source}", file=sys.stderr)
        return 1
    out = Path(args.out)
    if out.exists() and not args.force:
        print(f"✗ output exists (pass --force): {out}", file=sys.stderr)
        return 1
    types = parse_types(args.types)
    out.parent.mkdir(parents=True, exist_ok=True)

    written = 0
    with source.open(encoding="utf-8", newline="") as handle:
        reader = csv.DictReader(handle, delimiter=args.delimiter)
        if not reader.fieldnames:
            print("✗ CSV has no header row", file=sys.stderr)
            return 1
        unknown = [name for name in types if name not in reader.fieldnames]
        if unknown:
            print("✗ --types column(s) not in CSV: " + ", ".join(unknown), file=sys.stderr)
            return 1
        with out.open("w", encoding="utf-8") as sink:
            for row in reader:
                record = {}
                for name in reader.fieldnames:
                    value = row.get(name)
                    if value is None or (value == "" and not args.keep_empty):
                        continue
                    record[name] = convert(name, value, types)
                sink.write(json.dumps(record, ensure_ascii=False,
                                      separators=(",", ":")) + "\n")
                written += 1

    if written == 0:
        print("✗ no rows written", file=sys.stderr)
        return 1
    print(f"✓ wrote {written} rows -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
