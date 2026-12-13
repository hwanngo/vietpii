#!/usr/bin/env bash
# Xếp thư viện native vào `runtimes/<rid>/native/` để `dotnet pack` gom vào gói.
#
# Khác gem Ruby: một gói NuGet mang được CẢ NĂM nền tảng, vì NuGet tự chọn theo
# RID lúc chạy. Nên ở đây chỉ có một gói, không phải năm.
#
# Dùng: ci/stage_natives.sh <thư-mục-native>
# Thư mục ấy là artifact `native-*` đã gộp: <...>/vietpii/native/<nền-tảng>/<lib>
set -euo pipefail

cd "$(dirname "$0")/.."
native=$(cd "${1:?thiếu đường dẫn thư mục native}" && pwd)
dest=src/Vietpii/runtimes

rm -rf "$dest"

# Tên RID của .NET không trùng tên trong ma trận `native-libs`.
map=(
  "linux-x64     linux-x64    libvietpii_ffi.so"
  "linux-arm64   linux-arm64  libvietpii_ffi.so"
  "darwin-x64    osx-x64      libvietpii_ffi.dylib"
  "darwin-arm64  osx-arm64    libvietpii_ffi.dylib"
  "windows-x64   win-x64      vietpii_ffi.dll"
)

for row in "${map[@]}"; do
  read -r plat rid lib <<<"$row"
  src="$native/vietpii/native/$plat/$lib"
  [ -f "$src" ] || { echo "::error::thiếu $src"; exit 1; }
  mkdir -p "$dest/$rid/native"
  cp "$src" "$dest/$rid/native/"
  echo "  $rid/native/$lib"
done

find "$dest" -type f | sort
