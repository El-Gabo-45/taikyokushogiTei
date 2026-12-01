#!/usr/bin/env python3
"""deploy/chk_tk_buildcache.py — validate target cache reporting."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_buildcache.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / "target"
        (target / "debug").mkdir(parents=True)
        (target / "debug" / "app").write_bytes(b"x" * 2048)
        result = run(["--target", str(target), "--json", "--stale-days", "0"])
        assert result.returncode == 0, result.stderr
        report = json.loads(result.stdout)
        assert report["files"] == 1 and report["bytes"] >= 2048
        result = run(["--target", str(target), "--max-gb", "0.0000001"])
        assert result.returncode == 1
        result = run(["--target", str(Path(tmp) / "missing")])
        assert result.returncode == 0
    print("✓ test_build_cache passed")


if __name__ == "__main__":
    main()
