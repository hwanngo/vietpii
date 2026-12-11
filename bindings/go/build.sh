#!/usr/bin/env bash
# Dựng thư viện native mà cgo cần, rồi chép vào ./lib.
#
# Mặc định là **link tĩnh**: binary Go đi ra không phụ thuộc vào .so/.dylib nào
# ở máy đích, nên không phải lo LD_LIBRARY_PATH. Đổi lại binary to hơn khoảng
# 2 MB. Muốn link động thì xem README.md.
set -euo pipefail

cd "$(dirname "$0")"
root=$(cd ../.. && pwd)

cargo build --manifest-path "$root/Cargo.toml" -p vietpii-ffi --release

mkdir -p lib
cp "$root/target/release/libvietpii_ffi.a" lib/

# Header đi kèm module (xem README.md: vì sao có bản copy). Nếu nó lệch với bản
# sinh ra từ crate thì đây là lúc phát hiện, không phải lúc người dùng gặp lỗi
# link khó hiểu.
if ! diff -q "$root/crates/vietpii-ffi/include/vietpii.h" include/vietpii.h >/dev/null; then
  echo "cập nhật include/vietpii.h cho khớp crates/vietpii-ffi/include/vietpii.h" >&2
  cp "$root/crates/vietpii-ffi/include/vietpii.h" include/vietpii.h
fi

echo "xong: $(pwd)/lib/libvietpii_ffi.a"
