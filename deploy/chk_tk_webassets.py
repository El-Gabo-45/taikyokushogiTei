#!/usr/bin/env python3
"""deploy/chk_tk_webassets.py — validate built asset references."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(dist):
    return subprocess.run(["python3", "deploy/tk_webassets.py", "--dist", dist],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        dist = Path(tmp) / "dist"
        (dist / "assets").mkdir(parents=True)
        (dist / "assets" / "app.js").write_text("x", encoding="utf-8")
        (dist / "screenshots").mkdir()
        (dist / "screenshots" / "shot.png").write_bytes(b"png")
        index = dist / "index.html"
        index.write_text(
            '<link href="./assets/app.js"><img src="screenshots/shot.png">'
            '<a href="https://example.com">x</a>',
            encoding="utf-8",
        )
        result = run(str(dist))
        assert result.returncode == 0, result.stderr
        index.write_text(
            '<script src="./assets/missing.js"></script>', encoding="utf-8")
        result = run(str(dist))
        assert result.returncode == 1
        assert "missing.js" in result.stdout
    print("✓ test_web_assets passed")


if __name__ == "__main__":
    main()
