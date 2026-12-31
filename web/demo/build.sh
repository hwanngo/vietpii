#!/usr/bin/env bash
# Dựng wasm rồi đặt cạnh trang demo.
#
#   web/demo/build.sh              # chạy thử tại máy: đổ vào web/demo/pkg/
#   web/demo/build.sh docs/demo    # cho GitHub Pages: chép cả trang vào thư mục đó
set -euo pipefail
cd "$(dirname "$0")/../.."
dest="${1:-web/demo}"

bash crates/vietpii-wasm/build.sh

mkdir -p "$dest/pkg"
[ "$dest" = web/demo ] || cp web/demo/index.html "$dest/"
# Trang này phân phối bản dựng, nên giấy phép và NOTICE phải đi cùng.
for f in vietpii.js vietpii_bg.wasm LICENSE-MIT LICENSE-APACHE NOTICE-THIRD-PARTY.txt; do
  cp "crates/vietpii-wasm/pkg/$f" "$dest/pkg/"
done
echo "xong: $dest"
