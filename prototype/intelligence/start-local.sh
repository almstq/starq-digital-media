#!/bin/sh
set -eu
cd "$(dirname "$0")"
command -v cargo >/dev/null || { echo 'Rust is not installed. Contact VISION.'; exit 1; }
echo 'Local synthetic-data workspace: http://127.0.0.1:8787'
exec cargo run
