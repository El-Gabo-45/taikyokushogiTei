#!/usr/bin/env python3
"""deploy/chk_tk_envreport.py — validate environment reporting."""
import json
import subprocess
import sys


def main():
    result = subprocess.run(
        ["python3", "deploy/tk_envreport.py", "--json"],
        capture_output=True, text=True,
    )
    assert result.returncode == 0, result.stderr
    report = json.loads(result.stdout)
    for key in ("project", "os", "cpu", "memory", "disk", "tools"):
        assert key in report, key
    assert report["os"]["python"]
    assert report["tools"]["python" if False else "git"]["path"] is not None
    print("✓ test_env_report passed")


if __name__ == "__main__":
    main()
