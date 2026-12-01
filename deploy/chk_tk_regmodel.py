#!/usr/bin/env python3
"""deploy/chk_tk_regmodel.py — test model registration."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    root = Path(__file__).resolve().parent.parent
    repo_manifest = root / "models" / "manifest.json"
    original_manifest = repo_manifest.read_bytes() if repo_manifest.exists() else None
    register_script = Path(__file__).resolve().with_name("tk_regmodel.py")

    with tempfile.TemporaryDirectory() as tmp:
        temp_root = Path(tmp)
        model = temp_root / "test_model_reg.tkn"
        model.write_text("model\n", encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(register_script), str(model), "--run", "test_run"],
            cwd=temp_root,
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            print("✗ register_training_models failed")
            print(result.stderr)
            sys.exit(1)
        manifest = temp_root / "models" / "manifest.json"
        assert manifest.exists()
        entries = json.loads(manifest.read_text(encoding="utf-8"))
        assert len(entries) == 1
        assert entries[0]["model"] == str(model)
        assert entries[0]["run"] == "test_run"

    assert original_manifest == (
        repo_manifest.read_bytes() if repo_manifest.exists() else None
    ), "model registration test modified the repository manifest"
    print("✓ test_register_training_models passed")


if __name__ == "__main__":
    main()
