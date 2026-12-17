#!/usr/bin/env bash
# Serve the NAYR web app on localhost. No internet, no backend: Python's
# built-in static file server is the whole thing.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
port="${1:-8000}"
echo "NAYR web: http://localhost:$port/index.html"
echo "Camera page (needs localhost): http://localhost:$port/scan.html"
cd "$here"
exec python3 -m http.server "$port" --bind 127.0.0.1
