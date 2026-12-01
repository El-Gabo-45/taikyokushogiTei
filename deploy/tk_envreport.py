#!/usr/bin/env python3
"""deploy/tk_envreport.py — reproducible host/toolchain inventory.

Collects OS, CPU, memory, disk, git revision and the versions of the tools
the deploy pipeline depends on. Useful in bug reports and release notes.

    python3 deploy/tk_envreport.py
    python3 deploy/tk_envreport.py --json > env.json
"""
import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path


def tool_version(command):
    path = shutil.which(command)
    if not path:
        return {"path": None, "version": None}
    try:
        result = subprocess.run([path, "--version"], capture_output=True,
                                text=True, timeout=5, check=False)
    except (OSError, subprocess.TimeoutExpired):
        return {"path": path, "version": None}
    text = (result.stdout or result.stderr).strip()
    first = text.splitlines()[0] if text else None
    return {"path": path, "version": first}


def project_version(root):
    cargo = root / "Cargo.toml"
    try:
        text = cargo.read_text(encoding="utf-8")
    except OSError:
        return None
    section = re.search(r"(?ms)^\[package\](.*?)(?=^\[|\Z)", text)
    if not section:
        return None
    match = re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.MULTILINE)
    return match.group(1) if match else None


def git_info(root):
    if not shutil.which("git"):
        return {}
    try:
        commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=root,
                                capture_output=True, text=True, timeout=5)
        branch = subprocess.run(["git", "rev-parse", "--abbrev-ref", "HEAD"], cwd=root,
                                capture_output=True, text=True, timeout=5)
        status = subprocess.run(["git", "status", "--porcelain"], cwd=root,
                                capture_output=True, text=True, timeout=5)
    except (OSError, subprocess.TimeoutExpired):
        return {}
    return {
        "commit": commit.stdout.strip() or None,
        "branch": branch.stdout.strip() or None,
        "dirty": bool(status.stdout.strip()),
    }


def memory_gb():
    try:
        total = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
        available = os.sysconf("SC_AVPHYS_PAGES") * os.sysconf("SC_PAGE_SIZE")
        return round(total / 1e9, 1), round(available / 1e9, 1)
    except (AttributeError, OSError, ValueError):
        return None, None


def disk_gb(path):
    usage = shutil.disk_usage(path)
    return {
        "total_gb": round(usage.total / 1e9, 1),
        "used_gb": round(usage.used / 1e9, 1),
        "free_gb": round(usage.free / 1e9, 1),
    }


def collect(root):
    total_gb, available_gb = memory_gb()
    return {
        "timestamp": __import__("datetime").datetime.now().isoformat(timespec="seconds"),
        "project": {"version": project_version(root), "root": str(root)},
        "git": git_info(root),
        "os": {
            "platform": platform.platform(),
            "machine": platform.machine(),
            "python": platform.python_version(),
            "python_executable": sys.executable,
        },
        "cpu": {"logical": os.cpu_count()},
        "memory": {"total_gb": total_gb, "available_gb": available_gb},
        "disk": disk_gb(root),
        "tools": {
            name: tool_version(name)
            for name in ("rustc", "cargo", "node", "npm", "git", "make")
        },
    }


def main():
    parser = argparse.ArgumentParser(description="Report host and toolchain details.")
    parser.add_argument("--root", default=".", help="project root (default .)")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    root = Path(args.root)
    if not root.is_dir():
        print(f"✗ not a directory: {root}", file=sys.stderr)
        return 1
    report = collect(root)
    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
        return 0

    print(f"project: {report['project']['version']} at {report['project']['root']}")
    git = report["git"]
    if git:
        dirty = " (dirty)" if git["dirty"] else ""
        print(f"git: {git['branch']} @ {git['commit']}{dirty}")
    print(f"os: {report['os']['platform']} / {report['os']['machine']}")
    print(f"python: {report['os']['python']} ({report['os']['python_executable']})")
    print(f"cpu: {report['cpu']['logical']} logical")
    memory = report["memory"]
    if memory["total_gb"]:
        print(f"memory: {memory['total_gb']} GB total, {memory['available_gb']} GB available")
    disk = report["disk"]
    print(f"disk: {disk['free_gb']} GB free of {disk['total_gb']} GB")
    print("tools:")
    for name, info in report["tools"].items():
        print(f"  {name:<6} {info['version'] or 'not found'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
