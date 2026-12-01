#!/usr/bin/env python3
"""deploy/tk_httpcheck.py — smoke-test the engine's REST endpoints.

    python3 deploy/tk_httpcheck.py
    python3 deploy/tk_httpcheck.py --base http://host:8000 --path /api/health
    python3 deploy/tk_httpcheck.py --path /api/state --path /api/pieces --json

A path passes when it returns the expected HTTP status and, by default, valid
JSON. Connection errors and non-JSON bodies fail the check.
"""
import argparse
import json
import sys
import time
import urllib.error
import urllib.request


def check(url, timeout, expect_status, allow_non_json):
    request = urllib.request.Request(
        url, headers={"Accept": "application/json", "User-Agent": "tk-httpcheck"}
    )
    started = time.monotonic()
    status = None
    body = b""
    error = None
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            status = response.status
            body = response.read(2_000_000)
    except urllib.error.HTTPError as exc:
        status = exc.code
        body = exc.read(2_000_000)
    except urllib.error.URLError as exc:
        error = str(exc.reason)
    except OSError as exc:
        error = str(exc)
    elapsed_ms = round((time.monotonic() - started) * 1000, 1)

    parsed = None
    if body and not error:
        try:
            parsed = json.loads(body.decode("utf-8", errors="replace"))
        except json.JSONDecodeError as exc:
            error = f"invalid JSON: {exc.msg}"
    ok = error is None and status == expect_status
    if ok and parsed is None and not allow_non_json:
        ok = False
        error = "empty or non-JSON body"
    return {
        "url": url,
        "status": status,
        "bytes": len(body),
        "ms": elapsed_ms,
        "json": parsed is not None,
        "error": error,
        "ok": ok,
    }


def main():
    parser = argparse.ArgumentParser(description="Smoke-test HTTP endpoints.")
    parser.add_argument("--base", default="http://127.0.0.1:8000",
                        help="server base URL (default http://127.0.0.1:8000)")
    parser.add_argument("--path", action="append", default=None,
                        help="endpoint path (repeatable)")
    parser.add_argument("--timeout", type=float, default=5.0,
                        help="request timeout in seconds (default 5)")
    parser.add_argument("--expect-status", type=int, default=200,
                        help="expected HTTP status (default 200)")
    parser.add_argument("--allow-non-json", action="store_true",
                        help="accept successful responses without a JSON body")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    paths = args.path or ["/api/health", "/api/state", "/api/pieces"]
    base = args.base.rstrip("/")
    rows = []
    for path in paths:
        url = path if path.startswith(("http://", "https://")) else base + "/" + path.lstrip("/")
        rows.append(check(url, args.timeout, args.expect_status, args.allow_non_json))

    if args.json:
        print(json.dumps({"expected_status": args.expect_status, "results": rows},
                         indent=2))
    else:
        for row in rows:
            flag = "✓" if row["ok"] else "✗"
            detail = row["error"] or f"{row['status']} in {row['ms']} ms, {row['bytes']} B"
            print(f"{flag} {row['url']}: {detail}")
    failures = [row for row in rows if not row["ok"]]
    if failures:
        print(f"✗ HTTP CHECK: {len(failures)}/{len(rows)} failed", file=sys.stderr)
        return 1
    if not args.json:
        print(f"✓ HTTP CHECK: {len(rows)}/{len(rows)} healthy")
    return 0


if __name__ == "__main__":
    sys.exit(main())
