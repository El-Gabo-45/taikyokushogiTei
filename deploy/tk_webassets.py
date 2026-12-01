#!/usr/bin/env python3
"""deploy/tk_webassets.py — verify the built frontend references real files.

Parses `web/dist/index.html` and checks that every local `src`/`href`
(screenshots, assets, icons) exists in the build. Catches half-finished
builds and stale asset names before deploying.

    python3 deploy/tk_webassets.py
    python3 deploy/tk_webassets.py --dist web/dist --json
"""
import argparse
import json
import re
import sys
from pathlib import Path
from urllib.parse import unquote, urlsplit

LINK = re.compile(r"""(?:src|href)\s*=\s*["']([^"']+)["']""", re.IGNORECASE)


def is_local(url):
    if url.startswith(("//", "#")):
        return False
    return re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", url) is None


def main():
    parser = argparse.ArgumentParser(description="Validate built frontend assets.")
    parser.add_argument("--dist", default="web/dist", help="build directory (default web/dist)")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    parser.add_argument("--max-report", type=int, default=30,
                        help="missing paths listed (default 30)")
    args = parser.parse_args()

    dist = Path(args.dist)
    index = dist / "index.html"
    if not index.is_file():
        print(f"✗ missing build entrypoint: {index}", file=sys.stderr)
        return 1

    html = index.read_text(encoding="utf-8")
    references = []
    missing = []
    for raw in LINK.findall(html):
        if not is_local(raw):
            continue
        parts = urlsplit(raw)
        relative = unquote(parts.path)
        if not relative:
            continue
        if relative.startswith("/"):
            target = dist / relative.lstrip("/")
        else:
            target = dist / relative
        references.append({"url": raw, "path": str(target)})
        if not target.is_file():
            missing.append({"url": raw, "path": str(target)})

    report = {
        "dist": str(dist),
        "references": len(references),
        "missing": missing,
        "ok": not missing,
    }
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        print(f"dist: {dist}")
        print(f"local references: {len(references)}")
        for item in missing[: args.max_report]:
            print(f"  ✗ {item['url']} -> {item['path']}")
        if len(missing) > args.max_report:
            print(f"  … {len(missing) - args.max_report} more")
    if missing:
        print(f"✗ WEB ASSETS: {len(missing)} missing", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ WEB ASSETS: all referenced files exist")
    return 0


if __name__ == "__main__":
    sys.exit(main())
