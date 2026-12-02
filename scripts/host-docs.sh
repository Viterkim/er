#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

echo ""
echo "do the:"
echo "ssh -L 8585:127.0.0.1:8585 user@xxx.xxx.xxx"
echo ""

target_dir="${CARGO_TARGET_DIR:-${CARGO_BUILD_TARGET_DIR:-target}}"
doc_dir="$target_dir/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}doc"
CARGO_TARGET_DIR="$target_dir" cargo doc -p er --all-features --no-deps
python3 -m http.server 8585 --directory "$doc_dir" --bind 127.0.0.1
