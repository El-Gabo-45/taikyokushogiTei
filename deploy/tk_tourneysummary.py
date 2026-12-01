#!/usr/bin/env python3
"""deploy/tk_tourneysummary.py — standings from tournament result files.

Reads JSONL or JSON result files and builds per-player standings. Supported
row shapes (fields configurable):

    {"white": "A", "black": "B", "result": "1-0"}
    {"white": "A", "black": "B", "winner": "black"}
    {"player": "A", "opponent": "B", "score": 1.0}

    python3 deploy/tk_tourneysummary.py data/tourneys
    python3 deploy/tk_tourneysummary.py run.jsonl --result-field result
    python3 deploy/tk_tourneysummary.py results.json --json

Score is from White's point of view ("1-0" = White win, "0-1" = Black win,
"1/2-1/2" = draw). Unrecognized rows are counted and skipped, never fatal.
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
            files.extend(sorted(path.rglob("*.json")))
        else:
            files.append(path)
    return files


def iter_records(files):
    for path in files:
        if not path.is_file():
            raise SystemExit(f"✗ not a file: {path}")
        text = path.read_text(encoding="utf-8")
        if path.suffix.lower() == ".json":
            try:
                data = json.loads(text)
            except json.JSONDecodeError as exc:
                raise SystemExit(f"✗ {path}: invalid JSON: {exc.msg}") from None
            if isinstance(data, list):
                yield from (row for row in data if isinstance(row, dict))
            elif isinstance(data, dict):
                yield data
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            line = line.strip()
            if not line:
                continue
            try:
                record = json.loads(line)
            except json.JSONDecodeError as exc:
                raise SystemExit(
                    f"✗ {path}:{lineno}: invalid JSON: {exc.msg}"
                ) from None
            if isinstance(record, dict):
                yield record


def winner_from_result(text):
    value = text.strip().lower()
    if value in {"1-0", "1:0", "white", "w"}:
        return "white"
    if value in {"0-1", "0:1", "black", "b"}:
        return "black"
    if value in {"1/2-1/2", "0.5-0.5", "draw", "d", "½-½"}:
        return "draw"
    return None


def game_scores(record, white_field, black_field, result_field, winner_field):
    white = record.get(white_field)
    black = record.get(black_field)
    if white is None or black is None:
        if "player" in record and "opponent" in record:
            white, black = record["player"], record["opponent"]
        else:
            return None
    white, black = str(white), str(black)
    if result_field in record:
        winner = winner_from_result(str(record[result_field]))
    elif winner_field in record:
        winner = winner_from_result(str(record[winner_field]))
    elif "score" in record:
        try:
            score = float(record["score"])
        except (TypeError, ValueError):
            return None
        if score > 0.5:
            winner = "white"
        elif score < 0.5:
            winner = "black"
        else:
            winner = "draw"
    else:
        return None
    if winner is None:
        return None
    if winner == "white":
        return {white: 1.0, black: 0.0}, winner
    if winner == "black":
        return {white: 0.0, black: 1.0}, winner
    return {white: 0.5, black: 0.5}, winner


def main():
    parser = argparse.ArgumentParser(description="Summarize tournament results.")
    parser.add_argument("paths", nargs="+", help="JSONL/JSON result files or directories")
    parser.add_argument("--white-field", default="white", help="White player field")
    parser.add_argument("--black-field", default="black", help="Black player field")
    parser.add_argument("--result-field", default="result", help="result field")
    parser.add_argument("--winner-field", default="winner", help="winner field")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--top", type=int, default=0, help="show only top N players")
    args = parser.parse_args()

    files = collect_files(args.paths)
    if not files:
        print("✗ no result files found", file=sys.stderr)
        return 1

    standings = {}
    games = draws = skipped = 0
    for record in iter_records(files):
        parsed = game_scores(record, args.white_field, args.black_field,
                             args.result_field, args.winner_field)
        if parsed is None:
            skipped += 1
            continue
        scores, winner = parsed
        games += 1
        if winner == "draw":
            draws += 1
        for player, score in scores.items():
            entry = standings.setdefault(player, {"games": 0, "wins": 0,
                                                  "draws": 0, "losses": 0, "score": 0.0})
            entry["games"] += 1
            entry["score"] += score
            if winner == "draw":
                entry["draws"] += 1
            elif score == 1.0:
                entry["wins"] += 1
            else:
                entry["losses"] += 1

    if not standings:
        print("✗ no usable games found", file=sys.stderr)
        return 1
    table = []
    for player, entry in standings.items():
        score_rate = entry["score"] / entry["games"] if entry["games"] else 0.0
        table.append({"player": player, **entry, "score_rate": round(score_rate, 4)})
    table.sort(key=lambda row: (-row["score_rate"], -row["score"], row["player"]))
    if args.top > 0:
        table = table[: args.top]

    report = {"games": games, "draws": draws, "skipped": skipped,
              "files": len(files), "standings": table}
    if args.json:
        print(json.dumps(report, indent=2))
        return 0
    for rank, row in enumerate(table, 1):
        print(f"{rank:>3}. {row['player']:<24} "
              f"{row['score']:>5.1f}/{row['games']:<4} "
              f"({row['wins']}W {row['draws']}D {row['losses']}L) "
              f"rate {row['score_rate']:.3f}")
    print(f"games: {games} | draws: {draws} | skipped: {skipped}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
