#!/usr/bin/env python3
"""deploy/tk_selfcheck.py — run the deploy/ self-checks as one gate.

Discovers `deploy/chk_tk_*.py` and runs every one in parallel, from the
repository root, with a per-check timeout. Each check builds its own
temporary fixtures, so the suite is safe to run anywhere.

    python3 deploy/tk_selfcheck.py
    python3 deploy/tk_selfcheck.py --jobs 8 --verbose
    python3 deploy/tk_selfcheck.py 'chk_tk_json*' --list
    python3 deploy/tk_selfcheck.py --skip 'chk_tk_v4.py,chk_tk_v5.py'
    python3 deploy/tk_selfcheck.py --json

Exit code is 0 only when every discovered check passes.
"""
import argparse
import concurrent.futures
import fnmatch
import json
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CHECK_DIR = ROOT / "deploy"


def discover(patterns, skips):
    files = sorted(CHECK_DIR.glob("*.py"))
    selected = []
    for path in files:
        if not path.name.startswith("chk_tk_"):
            continue
        if patterns and not any(fnmatch.fnmatch(path.name, pat) for pat in patterns):
            continue
        if skips and any(fnmatch.fnmatch(path.name, pat) for pat in skips):
            continue
        selected.append(path)
    return selected


def run_check(path, python, timeout):
    started = time.monotonic()
    try:
        result = subprocess.run(
            [python, str(path.relative_to(ROOT))],
            cwd=ROOT, capture_output=True, text=True, timeout=timeout,
        )
        output = (result.stdout + result.stderr).strip()
        return {
            "name": path.name,
            "status": "pass" if result.returncode == 0 else "fail",
            "returncode": result.returncode,
            "duration": round(time.monotonic() - started, 2),
            "output": output,
        }
    except subprocess.TimeoutExpired as exc:
        output = ((exc.stdout or "") + (exc.stderr or "")).strip()
        return {
            "name": path.name,
            "status": "fail",
            "returncode": None,
            "duration": round(time.monotonic() - started, 2),
            "output": (output + f"\ntimeout after {timeout}s").strip(),
        }
    except OSError as exc:
        return {
            "name": path.name,
            "status": "fail",
            "returncode": None,
            "duration": round(time.monotonic() - started, 2),
            "output": str(exc),
        }


def tail(text, lines=8):
    parts = text.splitlines()
    return "\n".join(parts[-lines:])


def main():
    parser = argparse.ArgumentParser(description="Run every deploy self-check.")
    parser.add_argument("patterns", nargs="*", default=[],
                        help="filename globs (default: all chk_tk_*.py)")
    parser.add_argument("--skip", default="",
                        help="comma-separated filename globs to skip")
    parser.add_argument("--jobs", type=int, default=min(8, os.cpu_count() or 1),
                        help="parallel checks (default min(8, CPUs))")
    parser.add_argument("--timeout", type=float, default=120.0,
                        help="per-check timeout in seconds (default 120)")
    parser.add_argument("--python", default=sys.executable,
                        help="interpreter used for checks (default this one)")
    parser.add_argument("--list", action="store_true", help="list checks and exit")
    parser.add_argument("--fail-fast", action="store_true",
                        help="stop scheduling after the first failure")
    parser.add_argument("--verbose", action="store_true",
                        help="show output of passing checks too")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    if args.jobs < 1:
        parser.error("--jobs must be at least 1")
    skips = [item.strip() for item in args.skip.split(",") if item.strip()]
    checks = discover(args.patterns, skips)
    if not checks:
        print("✗ no deploy checks matched", file=sys.stderr)
        return 1
    if args.list:
        for path in checks:
            print(path.name)
        return 0

    started = time.monotonic()
    results = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
        futures = {pool.submit(run_check, path, args.python, args.timeout): path
                   for path in checks}
        cancelled = 0
        for future in concurrent.futures.as_completed(futures):
            if args.fail_fast and any(item["status"] == "fail" for item in results):
                future.cancel()
                cancelled += 1
                continue
            results.append(future.result())
    if cancelled:
        print(f"⚠ fail-fast: {cancelled} check(s) not run", file=sys.stderr)
    results.sort(key=lambda item: item["name"])

    elapsed = round(time.monotonic() - started, 2)
    failed = [item for item in results if item["status"] != "pass"]
    report = {
        "total": len(results),
        "passed": len(results) - len(failed),
        "failed": len(failed),
        "duration": elapsed,
        "jobs": args.jobs,
        "checks": results,
    }

    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for item in results:
            mark = "✓" if item["status"] == "pass" else "✗"
            detail = f" {item['duration']:>5.2f}s"
            if item["status"] != "pass":
                detail += f"  (exit {item['returncode']})"
            print(f"{mark} {item['name']:<32}{detail}")
            if item["status"] != "pass":
                for line in tail(item["output"]).splitlines():
                    print(f"    {line}")
            elif args.verbose and item["output"]:
                for line in item["output"].splitlines():
                    print(f"    {line}")
        print(f"\nchecks: {report['total']} | passed: {report['passed']} | "
              f"failed: {report['failed']} | {elapsed}s")

    if failed:
        print(f"✗ DEPLOY CHECKS: {len(failed)} failed", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ DEPLOY CHECKS: all passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
