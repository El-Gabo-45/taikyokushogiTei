#!/usr/bin/env python3
"""deploy/chk_tk_bench.py — test search benchmark against a stub USI engine."""
import subprocess
import sys
import tempfile
from pathlib import Path


# Minimal USI engine stub: answers usi/isready and replies bestmove+info to `go`.
USI_STUB = r'''#!/usr/bin/env python3
import sys
for line in sys.stdin:
    line = line.strip()
    if line == "usi":
        print("usiok", flush=True)
    elif line == "isready":
        print("readyok", flush=True)
    elif line.startswith("go depth "):
        depth = int(line.split()[-1])
        time_ms = max(1, depth * 10)
        nodes = depth * 1000
        nps = int(nodes / (time_ms / 1000.0))
        print(f"info depth {depth} nodes {nodes} time {time_ms} score cp 100 nps {nps}", flush=True)
        print("bestmove r33r2", flush=True)
    elif line == "quit":
        break
'''


def main():
    tool = Path(__file__).resolve().with_name("tk_bench.py")
    with tempfile.TemporaryDirectory() as tmp:
        # Stub engine that speaks enough USI for the benchmark to drive it.
        stub = Path(tmp) / "stub-engine"
        stub.write_text(USI_STUB, encoding="utf-8")
        stub.chmod(0o755)

        result = subprocess.run(
            [sys.executable, str(tool), "--bin", str(stub), "--depths", "6,8"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr
        assert "depth 6:" in result.stdout
        assert "depth 8:" in result.stdout
        assert "benchmark complete" in result.stdout
        assert "nps" in result.stdout

        missing = subprocess.run(
            [sys.executable, str(tool), "--bin", str(stub / "missing")],
            capture_output=True, text=True,
        )
        assert missing.returncode != 0
        assert "binary not found" in missing.stderr
    print("✓ test_benchmark_search passed")


if __name__ == "__main__":
    main()
