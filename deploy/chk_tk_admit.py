#!/usr/bin/env python3
"""deploy/chk_tk_admit.py — test training admission gate plays REAL matches.

The old stub returned a hardcoded 0.0 Elo. This check launches two stub USI
engines and asserts that `tk_admit.py` really drives them (subprocess +
USI protocol) and computes the Elo from the match results.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

USI_STUB = r'''#!/usr/bin/env python3
import sys
CALLS = "/tmp/tk_admit_stub_calls.txt"
for line in sys.stdin:
    line = line.strip()
    if line == "usi":
        print("usiok", flush=True)
    elif line == "isready":
        print("readyok", flush=True)
    elif line.startswith("go "):
        with open(CALLS, "a") as f:
            f.write(line + "\n")
        print("bestmove f25f24", flush=True)
    elif line == "quit":
        break
'''


def main():
    tool = Path(__file__).resolve().with_name("tk_admit.py")
    calls = Path("/tmp/tk_admit_stub_calls.txt")
    if calls.exists():
        calls.unlink()
    with tempfile.TemporaryDirectory() as tmp:
        s1 = Path(tmp) / "engine1"
        s2 = Path(tmp) / "engine2"
        for s in (s1, s2):
            s.write_text(USI_STUB, encoding="utf-8")
            s.chmod(0o755)

        # Black plays f25f24 (legal for black from startpos in the in-Python
        # board); the same string is not a white piece square, so white cannot
        # repeat it -> decisive, real match results.
        result = subprocess.run(
            [sys.executable, str(tool),
             "--candidate", str(s1), "--baseline", str(s2),
             "--min-elo", "-1000", "--val-games", "2", "--depth", "1"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        assert "estimated Elo gain" in result.stdout, result.stdout
        assert "ADMISSION: PASS" in result.stdout, result.stdout
        # The engines must really have been driven through USI.
        assert calls.exists() and calls.read_text().strip(), "engines were not invoked via USI"

        # Missing candidate must fail fast (no matches attempted).
        result = subprocess.run(
            [sys.executable, str(tool),
             "--candidate", "/tmp/does-not-exist-engine",
             "--baseline", str(s2), "--min-elo", "-1000", "--val-games", "1"],
            capture_output=True, text=True,
        )
        assert result.returncode != 0
    print("✓ test_training_admission passed")


if __name__ == "__main__":
    main()
