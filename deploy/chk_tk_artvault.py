#!/usr/bin/env python3
"""Verify NNUE artifacts are stored under their content hash."""
import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL = Path(__file__).resolve().with_name("tk_artvault.py")


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        source = root / "candidate.tkn"
        source.write_bytes(b"TKN1 test artifact")
        result = subprocess.run(
            [sys.executable, str(TOOL), "store", str(source)],
            cwd=root, capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        digest = hashlib.sha256(source.read_bytes()).hexdigest()
        stored = root / "data" / "artifacts" / f"{digest}.tkn"
        assert stored.read_bytes() == source.read_bytes()
        assert f"digest: {digest}" in result.stdout
    print("✓ test_nnue_artifact_vault passed")


if __name__ == "__main__":
    main()
