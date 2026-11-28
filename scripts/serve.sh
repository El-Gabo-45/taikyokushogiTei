#!/usr/bin/env bash
# Build the web frontend and start the HTTP server.
#
# This is the supported way to start the GUI. `cargo run` also works now
# (default-run + server in default features), but this script guarantees the
# frontend bundle in web/dist matches the sources before serving it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ "${SKIP_WEB_BUILD:-0}" != "1" ]]; then
  echo "==> building web frontend"
  (cd web && npm run build)
fi

echo "==> starting server on ${TAIKYOKU_BIND:-127.0.0.1:8000}"
exec cargo run --release --bin taikyokushogi-server -- "$@"
