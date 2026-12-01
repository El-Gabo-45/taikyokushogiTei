#!/usr/bin/env python3
"""deploy/tk_jsonlfields.py — inventory the fields of JSONL datasets.

Reports presence, JSON types and numeric ranges for every field. Useful
before writing feature code or after a generator/schema change.

    python3 deploy/tk_jsonlfields.py data/derived/positions
    python3 deploy/tk_jsonlfields.py labels.jsonl --json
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


def type_name(value):
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, int):
        return "int"
    if isinstance(value, float):
        return "float"
    if isinstance(value, str):
        return "str"
    if isinstance(value, list):
        return "list"
    if isinstance(value, dict):
        return "dict"
    return type(value).__name__


def inspect(path):
    fields = {}
    rows = blanks = 0
    with path.open(encoding="utf-8") as handle:
        for line in handle:
            text = line.strip()
            if not text:
                blanks += 1
                continue
            try:
                record = json.loads(text)
            except json.JSONDecodeError as exc:
                raise SystemExit(f"✗ {path}: invalid JSON: {exc.msg}") from None
            if not isinstance(record, dict):
                raise SystemExit(f"✗ {path}: row is not a JSON object")
            rows += 1
            for name, value in record.items():
                info = fields.setdefault(
                    name, {"present": 0, "null": 0, "types": {}, "min": None, "max": None}
                )
                info["present"] += 1
                kind = type_name(value)
                info["types"][kind] = info["types"].get(kind, 0) + 1
                if value is None:
                    info["null"] += 1
                elif isinstance(value, (int, float)) and not isinstance(value, bool):
                    if info["min"] is None or value < info["min"]:
                        info["min"] = value
                    if info["max"] is None or value > info["max"]:
                        info["max"] = value
    return {"rows": rows, "blank": blanks, "fields": fields}


def main():
    parser = argparse.ArgumentParser(description="Inventory JSONL fields.")
    parser.add_argument("paths", nargs="+", help="JSONL files or directories")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    files = collect_files(args.paths)
    if not files:
        print("✗ no JSONL files found", file=sys.stderr)
        return 1
    report = {}
    for path in files:
        if not path.is_file():
            print(f"✗ not a file: {path}", file=sys.stderr)
            return 1
        report[str(path)] = inspect(path)

    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
        return 0

    for name, data in report.items():
        print(f"{name}: {data['rows']} rows")
        fields = sorted(data["fields"].items(), key=lambda item: (-item[1]["present"], item[0]))
        for field, info in fields:
            types = ", ".join(f"{kind}×{count}" for kind, count in sorted(info["types"].items()))
            share = 100.0 * info["present"] / max(data["rows"], 1)
            line = f"  {field:<20} {share:5.1f}%  {types}"
            if info["min"] is not None:
                line += f"  range [{info['min']}, {info['max']}]"
            if info["null"]:
                line += f"  null×{info['null']}"
            print(line)
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
