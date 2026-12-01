#!/usr/bin/env python3
"""deploy/chk_tk_releasecheck.py — validate version consistency checks."""
import subprocess
import tempfile
from pathlib import Path


def main():
    result = subprocess.run(
        ["python3", "deploy/tk_releasecheck.py"], capture_output=True, text=True
    )
    assert result.returncode == 0, f"{result.stdout}\n{result.stderr}"
    assert "RELEASE CHECK: PASS" in result.stdout

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "web").mkdir()
        (root / "src-tauri").mkdir()
        (root / "Cargo.toml").write_text('[package]\nversion = "1.0.0"\n', encoding="utf-8")
        (root / "web" / "package.json").write_text('{"version": "2.0.0"}\n', encoding="utf-8")
        (root / "src-tauri" / "Cargo.toml").write_text(
            '[package]\nversion = "1.0.0"\n', encoding="utf-8")
        (root / "src-tauri" / "tauri.conf.json").write_text(
            '{"version": "1.0.0"}\n', encoding="utf-8")
        (root / "Cargo.lock").write_text(
            '[[package]]\nname = "taikyokushogi-tei"\nversion = "1.0.0"\n',
            encoding="utf-8")
        tauri_lock = root / "src-tauri" / "Cargo.lock"
        tauri_lock.write_text(
            '[[package]]\nname = "taikyokushogi-tauri"\nversion = "1.0.0"\n'
            '[[package]]\nname = "taikyokushogi-tei"\nversion = "1.0.0"\n',
            encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root)],
            capture_output=True, text=True,
        )
        assert result.returncode == 1

        (root / "web" / "package.json").write_text(
            '{"version": "1.0.0"}\n', encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root),
             "--expect", "1.0.0"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root),
             "--expect", "9.9.9"],
            capture_output=True, text=True,
        )
        assert result.returncode == 1
        assert "expected version 9.9.9" in result.stderr

        (root / "web" / "package.json").write_text(
            '{"version": "6.0.0"}\n', encoding="utf-8")
        (root / "Cargo.toml").write_text(
            '[package]\nversion = "6.0.0"\n', encoding="utf-8")
        (root / "Cargo.lock").write_text(
            '[[package]]\nname = "taikyokushogi-tei"\nversion = "6.0.0"\n',
            encoding="utf-8")
        (root / "src-tauri" / "Cargo.toml").write_text(
            '[package]\nversion = "5.1.5"\n', encoding="utf-8")
        (root / "src-tauri" / "tauri.conf.json").write_text(
            '{"version": "5.1.5"}\n', encoding="utf-8")
        tauri_lock.write_text(
            '[[package]]\nname = "taikyokushogi-tauri"\nversion = "5.1.5"\n'
            '[[package]]\nname = "taikyokushogi-tei"\nversion = "5.1.5"\n',
            encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root),
             "--expect", "6.0.0", "--allow-stale-tauri"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr

        (root / "src-tauri" / "tauri.conf.json").write_text(
            '{"version": "4.9.0"}\n', encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root),
             "--expect", "6.0.0", "--allow-stale-tauri"],
            capture_output=True, text=True,
        )
        assert result.returncode == 1

        tauri_lock.write_text(
            '[[package]]\nname = "taikyokushogi-tauri"\nversion = "9.9.9"\n'
            '[[package]]\nname = "taikyokushogi-tei"\nversion = "1.0.0"\n',
            encoding="utf-8")
        result = subprocess.run(
            ["python3", "deploy/tk_releasecheck.py", "--root", str(root),
             "--expect", "6.0.0"],
            capture_output=True, text=True,
        )
        assert result.returncode == 1
        assert "tauri-app-lock" in result.stdout
    print("✓ test_release_check passed")


if __name__ == "__main__":
    main()
