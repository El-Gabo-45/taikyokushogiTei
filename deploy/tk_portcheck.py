#!/usr/bin/env python3
"""deploy/tk_portcheck.py — assert a service port is open or closed.

    python3 deploy/tk_portcheck.py 127.0.0.1:8000
    python3 deploy/tk_portcheck.py 127.0.0.1:8000 --expect closed --bind
    python3 deploy/tk_portcheck.py host:8000 host:9000 --json
"""
import argparse
import json
import socket
import sys


def parse_target(text):
    if text.startswith("["):
        host, _, rest = text[1:].partition("]")
        if not rest.startswith(":"):
            raise ValueError("expected [host]:port")
        port_text = rest[1:]
    else:
        host, _, port_text = text.rpartition(":")
    if not host or not port_text:
        raise ValueError("expected host:port")
    port = int(port_text)
    if not 0 <= port <= 65535:
        raise ValueError("port out of range")
    return host, port


def probe(host, port, timeout, bind):
    if bind:
        try:
            infos = socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)
        except socket.gaierror as exc:
            return None, f"resolve failed: {exc}"
        family, socktype, proto, _canon, sockaddr = infos[0]
        sock = socket.socket(family, socktype, proto)
        try:
            sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            sock.bind(sockaddr)
        except OSError:
            state = "open"
        else:
            state = "closed"
        finally:
            sock.close()
        return state, None
    try:
        with socket.create_connection((host, port), timeout=timeout):
            return "open", None
    except OSError:
        return "closed", None


def main():
    parser = argparse.ArgumentParser(description="Check TCP port state.")
    parser.add_argument("targets", nargs="*", default=["127.0.0.1:8000"],
                        help="host:port targets (default 127.0.0.1:8000)")
    parser.add_argument("--expect", choices=("open", "closed"), default="open",
                        help="required state (default open)")
    parser.add_argument("--timeout", type=float, default=1.0,
                        help="connect timeout in seconds (default 1)")
    parser.add_argument("--bind", action="store_true",
                        help="test bindability instead of connecting")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    rows = []
    failed = False
    for text in args.targets:
        try:
            host, port = parse_target(text)
        except ValueError as exc:
            rows.append({"target": text, "state": None, "error": str(exc), "ok": False})
            failed = True
            continue
        state, error = probe(host, port, args.timeout, args.bind)
        ok = state == args.expect
        failed = failed or not ok
        rows.append({"target": text, "state": state, "error": error, "ok": ok})

    if args.json:
        print(json.dumps({"expect": args.expect, "bind": args.bind, "targets": rows},
                         indent=2))
    else:
        for row in rows:
            if row["error"]:
                print(f"✗ {row['target']}: {row['error']}")
            else:
                flag = "✓" if row["ok"] else "✗"
                print(f"{flag} {row['target']}: {row['state']} (expected {args.expect})")
    if failed:
        print("✗ PORT CHECK: FAIL", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ PORT CHECK: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
