#!/usr/bin/env bash
# Dựng gói npm. Kết quả vào crates/vietpii-wasm/pkg/.
#
#   ./crates/vietpii-wasm/build.sh            # cho trình duyệt (ESM)
#   ./crates/vietpii-wasm/build.sh nodejs     # cho Node
set -euo pipefail
cd "$(dirname "$0")"
TARGET="${1:-web}"
wasm-pack build --release --target "$TARGET" --out-name vietpii
echo
echo "kích thước:"
ls -lh pkg/*.wasm pkg/*.js | awk '{printf "  %-28s %s\n", $9, $5}'
