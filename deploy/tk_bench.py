#!/usr/bin/env python3
"""deploy/tk_bench.py — benchmark search performance against a real engine.

Drives the engine through the USI protocol (`usi` / `isready` /
`position startpos` / `go depth N`) and reports, for each requested depth,
the best move, nodes searched, elapsed time and nodes/sec.

    python3 deploy/tk_bench.py --depths 6,8,10 --bin target/release/taikyokushogi-usi
"""
import argparse
import queue
import re
import subprocess
import sys
import threading
import time
from pathlib import Path

INFO_NODES = re.compile(r"nodes\s+(\d+)")
INFO_TIME = re.compile(r"time\s+(\d+)")
INFO_SCORE = re.compile(r"score\s+cp\s+(-?\d+)")
BESTMOVE = re.compile(r"^bestmove\s+(\S+)")


class UsicError(RuntimeError):
    pass


def _start_reader(proc, line_queue):
    """Background thread: pull every line from engine stdout into a queue.

    Reading stdout in a dedicated thread avoids the select()+readline()
    buffering pitfalls of TextIOWrapper pipes.
    """
    def reader():
        try:
            for line in proc.stdout:
                line_queue.put(line.rstrip("\n"))
        finally:
            line_queue.put(None)  # EOF sentinel

    thread = threading.Thread(target=reader, daemon=True)
    thread.start()
    return thread


def _readline(line_queue, timeout):
    """Get one engine line from the queue, or None on timeout/EOF."""
    try:
        line = line_queue.get(timeout=timeout)
    except queue.Empty:
        return None
    return line  # None means EOF


def _expect(line_queue, token, timeout, label):
    """Read lines until `token` is found at line start; return matched line."""
    while True:
        line = _readline(line_queue, timeout)
        if line is None:
            raise UsicError(f"{label}: timed out waiting for {token!r}")
        if line.startswith(token):
            return line


def _send(proc, text):
    proc.stdin.write(text + "\n")
    proc.stdin.flush()


def run_bench(bin_path, depths, timeout=60.0):
    exe = Path(bin_path)
    if not exe.exists():
        print(f"✗ binary not found: {exe}", file=sys.stderr)
        sys.exit(1)

    print(f"==> Search benchmark: {exe}")
    try:
        proc = subprocess.Popen(
            [str(exe)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            bufsize=1,
        )
    except OSError as exc:
        print(f"✗ could not start engine: {exc}", file=sys.stderr)
        sys.exit(1)

    line_queue = queue.Queue()
    _start_reader(proc, line_queue)

    try:
        # USI handshake.
        _send(proc, "usi")
        _expect(line_queue, "usiok", timeout, "usi")
        _send(proc, "isready")
        _expect(line_queue, "readyok", timeout, "isready")

        for d in depths:
            _send(proc, "position startpos")
            _send(proc, f"go depth {d}")
            bestmove = None
            nodes = time_ms = score = None
            timed_out = False
            deadline = time.monotonic() + timeout
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    timed_out = True
                    break
                line = _readline(line_queue, remaining)
                if line is None:
                    timed_out = True
                    break
                if line.startswith("bestmove "):
                    m = BESTMOVE.match(line)
                    bestmove = m.group(1) if m else line.split(None, 1)[-1]
                    break
                if line.startswith("info "):
                    mn = INFO_NODES.search(line)
                    mt = INFO_TIME.search(line)
                    ms = INFO_SCORE.search(line)
                    if mn:
                        nodes = int(mn.group(1))
                    if mt:
                        time_ms = int(mt.group(1))
                    if ms:
                        score = int(ms.group(1))

            if timed_out:
                print(f"    depth {d}: ✗ timed out after {timeout:.0f}s", file=sys.stderr)
                continue

            if nodes and time_ms:
                nps = nodes / (time_ms / 1000.0)
            else:
                nps = None
            t_str = f"{time_ms} ms" if time_ms is not None else "n/a"
            nps_str = f"{nps:,.0f}" if nps is not None else "n/a"
            score_str = f"{score} cp" if score is not None else "n/a"
            print(
                f"    depth {d}: bestmove {bestmove}  nodes {nodes or '-'}  "
                f"time {t_str}  score {score_str}  nps {nps_str}"
            )

        _send(proc, "quit")
        print("✓ benchmark complete")
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def main():
    ap = argparse.ArgumentParser(description="Benchmark search performance (real engine via USI).")
    ap.add_argument("--bin", default="target/release/taikyokushogi-usi",
                    help="engine binary path (default target/release/taikyokushogi-usi)")
    ap.add_argument("--depths", default="6,8,10",
                    help="comma-separated depths (default 6,8,10)")
    ap.add_argument("--timeout", type=float, default=60.0,
                    help="per-search timeout in seconds (default 60)")
    args = ap.parse_args()
    try:
        depths = [int(x.strip()) for x in args.depths.split(",") if x.strip()]
    except ValueError:
        ap.error("--depths must be comma-separated integers")
    if not depths:
        ap.error("--depths requires at least one depth")
    run_bench(args.bin, depths, args.timeout)


if __name__ == "__main__":
    main()
