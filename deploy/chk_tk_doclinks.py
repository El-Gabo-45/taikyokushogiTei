#!/usr/bin/env python3
"""deploy/chk_tk_doclinks.py — validate relative Markdown links."""
import subprocess
import sys
import tempfile
from pathlib import Path


def run(args):
    return subprocess.run(["python3", "deploy/tk_doclinks.py", *args],
                          capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "target.md").write_text("# Hello World\n", encoding="utf-8")
        good = root / "good.md"
        good.write_text("[target](target.md#hello-world)\n", encoding="utf-8")
        result = run([str(good), "--anchors"])
        assert result.returncode == 0, result.stderr + result.stdout
        bad = root / "bad.md"
        bad.write_text("[missing](nope.md)\n[anchor](target.md#nope)\n",
                       encoding="utf-8")
        result = run([str(bad), "--anchors"])
        assert result.returncode == 1
        assert "missing path" in result.stdout and "missing anchor" in result.stdout
    print("✓ test_doc_links passed")


if __name__ == "__main__":
    main()
