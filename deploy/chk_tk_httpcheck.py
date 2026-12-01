#!/usr/bin/env python3
"""deploy/chk_tk_httpcheck.py — validate REST smoke checks."""
import json
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/ok":
            body = json.dumps({"ok": True}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_response(404)
            self.end_headers()

    def log_message(self, *_args):
        pass


def main():
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        result = subprocess.run(
            ["python3", "deploy/tk_httpcheck.py", "--base", base, "--path", "/ok"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr + result.stdout
        result = subprocess.run(
            ["python3", "deploy/tk_httpcheck.py", "--base", base, "--path", "/missing"],
            capture_output=True, text=True,
        )
        assert result.returncode == 1
        result = subprocess.run(
            ["python3", "deploy/tk_httpcheck.py", "--base", base, "--path", "/missing",
             "--expect-status", "404", "--allow-non-json"],
            capture_output=True, text=True,
        )
        assert result.returncode == 0, result.stderr + result.stdout
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=2)
    print("✓ test_http_check passed")


if __name__ == "__main__":
    main()
