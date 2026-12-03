#!/usr/bin/env python3
"""Verify NNUE field metadata follows the frozen architecture."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOL = ROOT / "deploy" / "tk_nnuefield.py"


def main():
    spec = json.loads((ROOT / "rules" / "nnue_arch.json").read_text(encoding="utf-8"))
    with tempfile.TemporaryDirectory() as tmp:
        output = Path(tmp) / "field.json"
        result = subprocess.run(
            [sys.executable, str(TOOL), "--out", str(output)],
            cwd=tmp, capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        field = json.loads(output.read_text(encoding="utf-8"))
        assert field["num_squares"] == spec["num_squares"]
        assert field["num_classes"] == spec["num_classes"]
        assert field["feature_count"] == 2 * spec["num_classes"] * spec["num_squares"]
        assert field["thresholds_pieces"] == spec["thresholds_pieces"]
        assert field["arch_hash"]
        assert "sq64" not in field
    print("✓ test_nnuefield_architecture passed")


if __name__ == "__main__":
    main()
