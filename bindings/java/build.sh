#!/usr/bin/env bash
# Dựng thư viện native cho nền tảng đang chạy và đặt vào src/main/resources,
# nơi NativeLibrary tìm nó trong classpath.
#
# Chạy cái này trước `mvn test`. Nếu bạn dùng artifact phát hành (có nhúng thư
# viện cho các nền tảng phổ biến) thì không cần.
set -euo pipefail

cd "$(dirname "$0")"
root=$(cd ../.. && pwd)

cargo build --manifest-path "$root/Cargo.toml" -p vietpii-ffi --release

case "$(uname -s)" in
  Darwin) lib=libvietpii_ffi.dylib ;;
  Linux)  lib=libvietpii_ffi.so ;;
  MINGW*|MSYS*|CYGWIN*) lib=vietpii_ffi.dll ;;
  *) echo "nền tảng không nhận ra: $(uname -s)" >&2; exit 1 ;;
esac

case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  platform=darwin-arm64 ;;
  Darwin-x86_64) platform=darwin-x64 ;;
  Linux-aarch64) platform=linux-arm64 ;;
  Linux-x86_64)  platform=linux-x64 ;;
  MINGW*|MSYS*|CYGWIN*) platform=windows-x64 ;;
  *) echo "nền tảng không nhận ra: $(uname -s)-$(uname -m)" >&2; exit 1 ;;
esac

dest="src/main/resources/vietpii/native/$platform"
mkdir -p "$dest"
cp "$root/target/release/$lib" "$dest/"

echo "xong: $(pwd)/$dest/$lib"
