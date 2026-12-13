#!/usr/bin/env bash
# Dựng một gem cho mỗi nền tảng, cộng một gem chung làm dự phòng.
#
# Vì sao phải nhiều gem: `Vietpii::Native.candidates` tìm `vendor/` ở MỘT đường
# dẫn cố định, không có hậu tố kiến trúc. Một gem không mang nổi năm thư viện ở
# cùng chỗ đó, nên RubyGems giải bằng platform gem — `gem install vietpii` tự
# chọn bản khớp máy.
#
# Dùng: ci/build_gems.sh <thư-mục-native>
# Thư mục ấy là artifact `native-*` đã gộp, tức có dạng
# <thư-mục-native>/vietpii/native/<nền-tảng>/<thư-viện>.
set -euo pipefail

cd "$(dirname "$0")/.."
native=$(cd "${1:?thiếu đường dẫn thư mục native}" && pwd)

rm -f ./*.gem
rm -rf vendor

# Gem chung đi TRƯỚC, lúc chưa có vendor/: nó cố ý không nhúng thư viện nào.
echo "== gem chung (không nhúng thư viện)"
gem build vietpii.gemspec

# Tên platform của RubyGems không trùng tên trong ma trận `native-libs`, nên ánh
# xạ tường minh ở đây thay vì đoán.
map=(
  "linux-x64     x86_64-linux    libvietpii_ffi.so"
  "linux-arm64   aarch64-linux   libvietpii_ffi.so"
  "darwin-x64    x86_64-darwin   libvietpii_ffi.dylib"
  "darwin-arm64  arm64-darwin    libvietpii_ffi.dylib"
  "windows-x64   x64-mingw-ucrt  vietpii_ffi.dll"
)

for row in "${map[@]}"; do
  read -r plat gemplat lib <<<"$row"
  src="$native/vietpii/native/$plat/$lib"
  [ -f "$src" ] || { echo "::error::thiếu $src"; exit 1; }
  rm -rf vendor && mkdir -p vendor
  cp "$src" vendor/
  echo "== gem $gemplat ($lib)"
  VIETPII_GEM_PLATFORM="$gemplat" gem build vietpii.gemspec
done

rm -rf vendor
ls -l ./*.gem
