#!/usr/bin/env bash
# Build a static site for GitHub Pages: current web frontend + wasm engine.
# Output: web/dist/ (ready for actions/upload-pages-artifact).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

bash scripts/build-wasm.sh

echo "==> building web frontend"
(cd web && npm run build)

echo "==> copying wasm package into web/dist/wasm"
rm -rf web/dist/wasm
mkdir -p web/dist/wasm
cp web/wasm-pkg/*.js web/wasm-pkg/*.wasm web/wasm-pkg/*.d.ts web/dist/wasm/
echo "==> verifying current WASM interface screenshot"
test -s web/dist/screenshots/full-view.png
echo "==> verifying built asset references"
python3 deploy/tk_webassets.py
echo "==> static site ready in web/dist"
