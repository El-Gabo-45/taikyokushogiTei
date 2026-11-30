#!/usr/bin/env bash
# Phone access in one command: build, serve on 0.0.0.0, print a scannable QR
# code and the plain URL. No IP typing. Optional HTTPS tunnel via cloudflared,
# ngrok when available (cloudflared can be downloaded as a fallback).
#
#   ./scripts/phone.sh            # LAN URL + QR (auto: tunnel if tool exists)
#   ./scripts/phone.sh lan        # force LAN
#   ./scripts/phone.sh tunnel     # force a public HTTPS tunnel
#   PHONE_PORT=8001 ./scripts/phone.sh
#   SKIP_WEB_BUILD=1 ./scripts/phone.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="${1:-auto}"
PORT="${PHONE_PORT:-8000}"
LOG="$(mktemp -t taikyoku-phone-XXXXXX.log)"
SERVER_PID=""
TUNNEL_PID=""

usage() { echo "usage: $0 [auto|lan|tunnel]" >&2; exit 2; }
case "$MODE" in auto|lan|tunnel) ;; *) usage ;; esac

port_available() {
  python3 -c 'import socket, sys
s = socket.socket()
try:
    s.bind(("0.0.0.0", int(sys.argv[1])))
except OSError:
    sys.exit(1)
finally:
    s.close()' "$1"
}

if [[ -z "${PHONE_PORT:-}" ]]; then
  while ! port_available "$PORT"; do
    echo "port ${PORT} is busy; trying $((PORT + 1))"
    PORT=$((PORT + 1))
  done
elif ! port_available "$PORT"; then
  echo "port ${PORT} is busy; retry with PHONE_PORT=<port> make phone" >&2
  exit 1
fi
BIND="0.0.0.0:${PORT}"

cleanup() {
  [ -n "$TUNNEL_PID" ] && kill "$TUNNEL_PID" 2>/dev/null || true
  [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true
  rm -f "$LOG" "$LOG.tunnel" "$LOG.tunnel.pid"
}
trap cleanup EXIT INT TERM

echo "==> building web frontend"
if [[ "${SKIP_WEB_BUILD:-0}" != "1" ]]; then
  (cd web && npm run build)
else
  echo "    skipped (SKIP_WEB_BUILD=1)"
fi

echo "==> starting server on ${BIND}"
if ! port_available "$PORT"; then
  echo "port ${PORT} became busy before server startup; retry with PHONE_PORT=<port> make phone" >&2
  exit 1
fi
TAIKYOKU_BIND="$BIND" cargo run --release --features server --bin taikyokushogi-server >"$LOG" 2>&1 &
SERVER_PID=$!

# Wait until the server actually answers.
for _ in $(seq 1 60); do
  if ! kill -0 "$SERVER_PID" 2>/dev/null; then
    echo "server failed to start:" >&2
    tail -20 "$LOG" >&2
    exit 1
  fi
  if curl -fsS "http://127.0.0.1:${PORT}/" >/dev/null 2>&1; then break; fi
  sleep 0.5
done
if ! curl -fsS "http://127.0.0.1:${PORT}/" >/dev/null 2>&1; then
  echo "server did not become ready on port ${PORT}" >&2
  tail -20 "$LOG" >&2
  exit 1
fi

show_qr() {
  local url="$1"
  echo
  echo "  Scan this QR with your phone camera:"
  echo
  python3 scripts/qr.py "$url"
  echo
  echo "  Or open: $url"
  echo
}

find_tunnel_tool() {
  if command -v cloudflared >/dev/null 2>&1; then echo "cloudflared"; return; fi
  if [[ -x /tmp/opencode/cloudflared ]]; then echo "/tmp/opencode/cloudflared"; return; fi
  if command -v ngrok >/dev/null 2>&1; then echo "ngrok"; return; fi
  echo ""
}

ensure_cloudflared() {
  [[ -x /tmp/opencode/cloudflared ]] && return 0
  echo "downloading cloudflared to /tmp/opencode/cloudflared ..."
  mkdir -p /tmp/opencode
  if curl -fsSL --max-time 60 \
      -o /tmp/opencode/cloudflared \
      https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64; then
    chmod +x /tmp/opencode/cloudflared
    return 0
  fi
  return 1
}

URL=""

if [[ "$MODE" == "tunnel" || "$MODE" == "auto" ]]; then
  TOOL="$(find_tunnel_tool)"
  if [[ -z "$TOOL" ]]; then
    ensure_cloudflared && TOOL="/tmp/opencode/cloudflared"
  fi
  if [[ -z "$TOOL" ]]; then
    echo "no tunnel tool available; falling back to LAN" >&2
  else
    case "$TOOL" in
      *cloudflared)
        "$TOOL" tunnel --url "http://127.0.0.1:${PORT}" >"$LOG.tunnel" 2>&1 &
        TUNNEL_PID=$!
        ;;
      ngrok)
        ngrok http "$PORT" --log=stdout >"$LOG.tunnel" 2>&1 &
        TUNNEL_PID=$!
        ;;
    esac
    # Poll the tunnel log for a public URL.
    for _ in $(seq 1 60); do
      URL="$(grep -Eo 'https://[A-Za-z0-9.-]+\.(trycloudflare\.com|ngrok[^ ]*|loca\.lt)' "$LOG.tunnel" 2>/dev/null | head -1 || true)"
      [[ -n "$URL" ]] && break
      sleep 0.5
    done
    if [[ -z "$URL" ]]; then
      echo "tunnel did not produce a URL; falling back to LAN" >&2
      tail -10 "$LOG.tunnel" >&2 || true
    fi
  fi
fi

if [[ -z "$URL" ]]; then
  IP="$(ip -4 -o addr show scope global 2>/dev/null | awk '{print $4}' | cut -d/ -f1 | head -1 || true)"
  [[ -z "$IP" ]] && IP="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
  if [[ -z "$IP" ]]; then
    echo "could not detect a LAN IP; connect the phone to the same Wi-Fi" >&2
    exit 1
  fi
  URL="http://${IP}:${PORT}/"
fi

echo "  Phone URL ready:"
show_qr "$URL"
echo "Press Ctrl+C to stop the server and tunnel."
wait "$SERVER_PID"
