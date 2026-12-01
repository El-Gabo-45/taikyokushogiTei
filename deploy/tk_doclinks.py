#!/usr/bin/env python3
"""deploy/tk_doclinks.py — check relative links in Markdown files.

    python3 deploy/tk_doclinks.py
    python3 deploy/tk_doclinks.py README.md docs --anchors
    python3 deploy/tk_doclinks.py --json

External URLs are ignored (no network access). With `--anchors`, links to
Markdown headings are validated using GitHub-style slugs.
"""
import argparse
import json
import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

LINK = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
HEADING = re.compile(r"^(#{1,6})\s+(.*\S)\s*$")
SKIP_DIRS = {".git", "target", "node_modules", "__pycache__", "web/dist"}


def markdown_files(paths):
    files = []
    for raw in paths:
        path = Path(raw)
        if path.is_dir():
            for candidate in sorted(path.rglob("*.md")):
                if any(part in SKIP_DIRS for part in candidate.parts):
                    continue
                files.append(candidate)
        elif path.suffix.lower() == ".md":
            files.append(path)
        else:
            raise SystemExit(f"✗ not a Markdown file or directory: {path}")
    return files


def slug(text):
    value = text.strip().lower()
    value = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", value)
    value = re.sub(r"[^\w\s-]", "", value)
    value = re.sub(r"\s+", "-", value).strip("-")
    return value


def anchors(path):
    names = set()
    for line in path.read_text(encoding="utf-8").splitlines():
        match = HEADING.match(line)
        if match:
            names.add(slug(match.group(2)))
    return names


def link_target(raw):
    text = raw.strip()
    if not text:
        return ""
    if text.startswith("<") and ">" in text:
        return text[1:text.index(">")]
    return text.split()[0].strip("<>")


def is_external(target):
    if target.startswith(("//", "#")):
        return False
    return bool(re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", target))


def main():
    parser = argparse.ArgumentParser(description="Check relative Markdown links.")
    parser.add_argument("paths", nargs="*", default=["README.md", "docs", "web/README.md"],
                        help="Markdown files/directories (default README.md docs web/README.md)")
    parser.add_argument("--anchors", action="store_true",
                        help="also validate #heading anchors")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--max-report", type=int, default=20,
                        help="broken links listed (default 20)")
    args = parser.parse_args()

    files = markdown_files(args.paths)
    if not files:
        print("✗ no Markdown files found", file=sys.stderr)
        return 1
    cache = {}
    broken = []
    checked = 0
    for source in files:
        text = source.read_text(encoding="utf-8")
        for raw in LINK.findall(text):
            target = link_target(raw)
            if not target or is_external(target):
                continue
            parts = urlsplit(target)
            relative = unquote(parts.path)
            destination = source if not relative else (source.parent / relative)
            checked += 1
            if not destination.exists():
                broken.append({"source": str(source), "target": target,
                               "reason": "missing path"})
                continue
            if args.anchors and parts.fragment and destination.suffix.lower() == ".md":
                if destination not in cache:
                    cache[destination] = anchors(destination)
                if parts.fragment.lower() not in cache[destination]:
                    broken.append({"source": str(source), "target": target,
                                   "reason": "missing anchor"})

    report = {"files": len(files), "links": checked, "broken": broken,
              "ok": not broken}
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in broken[: args.max_report]:
            print(f"  ✗ {item['source']}: {item['target']} ({item['reason']})")
        if len(broken) > args.max_report:
            print(f"  … {len(broken) - args.max_report} more")
        print(f"checked {checked} relative link(s) in {len(files)} file(s)")
    if broken:
        print(f"✗ DOC LINKS: {len(broken)} broken", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ DOC LINKS: all relative links resolve")
    return 0


if __name__ == "__main__":
    sys.exit(main())
