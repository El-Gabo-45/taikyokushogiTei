#!/usr/bin/env python3
"""deploy/chk_tk_portcheck.py — validate open/closed port probing."""
import json
import socket
import subprocess
import sys


def free_port():
    sock = socket.socket()
    sock.bind(("127.0.0.1", 0))
    port = sock.getsockname()[1]
    sock.close()
    return port


def run(args):
    return subprocess.run(["python3", "deploy/tk_portcheck.py", *args],
                          capture_output=True, text=True)


def main():
    port = free_port()
    target = f"127.0.0.1:{port}"
    result = run([target, "--expect", "closed", "--json"])
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout)["targets"][0]["state"] == "closed"

    listener = socket.socket()
    listener.bind(("127.0.0.1", port))
    listener.listen(1)
    try:
        result = run([target, "--expect", "open"])
        assert result.returncode == 0, result.stderr + result.stdout
        result = run([target, "--expect", "closed"])
        assert result.returncode == 1
    finally:
        listener.close()
    print("✓ test_port_check passed")


if __name__ == "__main__":
    main()
