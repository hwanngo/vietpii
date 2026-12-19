#!/usr/bin/env bash
# Kiểm những gói ĐÃ PHÁT HÀNH, bằng đúng lệnh cài mà README bảo người ta gõ.
#
# Vì sao cần, khi kho đã có 300+ test: mọi test kia chạy TRONG cây mã nguồn,
# nên chúng luôn có mã nguồn để dựa vào. Chúng không thể phát hiện một gói
# thiếu file, một wheel dựng sai nền tảng, hay một thư viện native không nằm ở
# đường dẫn mà runtime đi tìm. Bài test này mua đúng những thứ đó, và chỉ những
# thứ đó.
#
# Mỗi lần chạy dựng lại từ đầu trong `.work/`, và `.work/` bị git bỏ qua. Các
# thư mục project ở đây là khung: chúng KHÔNG khai vietpii, vì chính việc thêm
# nó là thứ đang được kiểm.
#
#   ./run-all.sh            kiểm bốn binding
#   ./run-all.sh --with-cli kiểm thêm CLI (biên dịch lâu, vài phút)
set -uo pipefail

cd "$(dirname "$0")"
HERE=$(pwd)
ROOT=$(cd .. && pwd)
WORK="$HERE/.work"

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
export LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1

with_cli=0
[ "${1:-}" = "--with-cli" ] && with_cli=1

rm -rf "$WORK" && mkdir -p "$WORK"

fail=0
report() {
  if [ "$2" -eq 0 ]; then echo ">>> $1: OK"; else echo ">>> $1: HỎNG"; fail=1; fi
}

echo "=============== Rust · crates.io"
cp -R rust-app "$WORK/rust-app"
(
  cd "$WORK/rust-app"
  cargo add vietpii && cargo run --quiet
)
report "Rust" $?

echo
echo "=============== Python · PyPI"
mkdir -p "$WORK/python-app" && cp python-app/main.py "$WORK/python-app/"
(
  cd "$WORK/python-app"
  python3 -m venv .venv
  ./.venv/bin/pip install --quiet --upgrade pip
  ./.venv/bin/pip install --quiet vietpii
  ./.venv/bin/python main.py
)
report "Python" $?

echo
echo "=============== Node · npm"
mkdir -p "$WORK/node-app" && cp node-app/package.json node-app/main.mjs "$WORK/node-app/"
(
  cd "$WORK/node-app"
  # `@next`, không phải thẻ mặc định. Mọi bản đang công khai đều là prerelease,
  # nên `latest` cũng trỏ một prerelease — npm bắt `latest` phải trỏ vào đâu đó.
  # Vẫn ghi `@next` vì đó đúng là lệnh README bảo người ta dùng, và vì khi 0.1.0
  # ra thì `latest` sẽ là bản ổn định còn bài này vẫn phải đo bản mới nhất.
  npm install --silent vietpii-wasm@next
  node main.mjs
)
report "Node" $?

echo
echo "=============== Go · go get"
# cgo phải link một thư viện tĩnh, và `go get` không dựng được nó: thư mục
# `lib` trong module cache là chỉ-đọc. Dựng ở kho rồi trỏ CGO_LDFLAGS vào —
# đúng cách mà bindings/go/README.md mô tả cho người dùng `go get`.
mkdir -p "$WORK/go-app" && cp go-app/main.go "$WORK/go-app/"
(
  cd "$ROOT" && cargo build --release -p vietpii-ffi --quiet
) && (
  cd "$WORK/go-app"
  go mod init example.com/smoke
  go get github.com/hwanngo/vietpii/bindings/go
  CGO_LDFLAGS="-L$ROOT/target/release" go run .
)
report "Go" $?

if [ "$with_cli" -eq 1 ]; then
  echo
  echo "=============== CLI · cargo install"
  # --root giữ nó trong .work: một bài test không nên lặng lẽ cài gì vào
  # ~/.cargo/bin của người chạy.
  (
    cd "$WORK"
    cargo install vietpii-cli --root "$WORK/cli" --quiet
    echo "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678" | "$WORK/cli/bin/vietpii" analyze
  )
  report "CLI" $?
fi

echo
if [ "$fail" -eq 0 ]; then echo "TẤT CẢ ĐỀU CHẠY"; else echo "CÓ CÁI HỎNG"; fi
exit "$fail"
