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
import os
import sys
CALLS = "/tmp/tk_admit_stub_calls.txt"
with open(CALLS, "a") as f:
    f.write("net=" + os.environ.get("TAIKYOKU_NET", "") + "\n")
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
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        calls = root / "calls.txt"
        stub = USI_STUB.replace("/tmp/tk_admit_stub_calls.txt", str(calls))
        s1 = root / "engine1"
        s2 = root / "engine2"
        net1 = root / "candidate.tkn"
        net2 = root / "baseline.tkn"
        for s in (s1, s2):
            s.write_text(stub, encoding="utf-8")
            s.chmod(0o755)
        net1.write_text("candidate\n", encoding="utf-8")
        net2.write_text("baseline\n", encoding="utf-8")

        # The stub must receive the network assigned to its engine process.
        result = subprocess.run(
            [sys.executable, str(tool),
             "--candidate", str(s1), "--baseline", str(s2),
             "--candidate-net", str(net1), "--baseline-net", str(net2),
             "--min-elo", "-1000", "--val-games", "2", "--depth", "1",
             "--max-plies", "20"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        assert "estimated Elo gain" in result.stdout, result.stdout
        assert "ADMISSION: PASS" in result.stdout, result.stdout
        # The engines must really have been driven through USI.
        assert calls.exists() and calls.read_text().strip(), "engines were not invoked via USI"
        called_nets = calls.read_text(encoding="utf-8")
        assert str(net1.resolve()) in called_nets, called_nets
        assert str(net2.resolve()) in called_nets, called_nets

        checkpoint = root / "checkpoint.pt"
        checkpoint.write_text("not an exported network\n", encoding="utf-8")
        result = subprocess.run(
            [sys.executable, str(tool),
             "--candidate", str(s1), "--baseline", str(s2),
             "--candidate-net", str(checkpoint), "--baseline-net", str(net2)],
            capture_output=True, text=True,
        )
        assert result.returncode != 0
        assert "export .pt checkpoints" in result.stderr, result.stderr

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
