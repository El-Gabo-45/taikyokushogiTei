#!/usr/bin/env bash
# Compatibility entrypoint. CI checks live in scripts/ci-check.sh.
set -euo pipefail
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
exec bash "$SCRIPT_DIR/../scripts/ci-check.sh" "$@"