#!/usr/bin/env bash
# Dựng gói npm. Kết quả vào crates/vietpii-wasm/pkg/.
#
#   ./crates/vietpii-wasm/build.sh            # cho trình duyệt (ESM)
#   ./crates/vietpii-wasm/build.sh nodejs     # cho Node
set -euo pipefail
cd "$(dirname "$0")"
TARGET="${1:-web}"
# `s` thay vì `3`: file nén nhỏ hơn khoảng 11%, quét chậm hơn khoảng 10%. Đặt ở đây chứ
# không ở `[profile.release]`, để các gói khác vẫn dựng cho nhanh.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s
wasm-pack build --release --target "$TARGET" --out-name vietpii
# Entry point cho Node, cộng bản đồ `exports` trỏ nó vào điều kiện "node".
# wasm-pack không sinh được hai thứ này, và sửa tay pkg/ thì lần build sau mất.
#
# Trình duyệt và bundler đi nhánh "default", tức vietpii.js như cũ — thêm Node
# không đổi gì ở phía trình duyệt.
cp js/node.mjs pkg/node.mjs
cp NOTICE-THIRD-PARTY.txt pkg/
python3 - <<'PATCH'
import json

with open("pkg/package.json", encoding="utf-8") as f:
    pkg = json.load(f)

# README.md: npm vẫn đóng gói README dù `files` không kể tên nó, nhưng dựa vào
# một hành vi ngầm cho thứ mà **chỉ nhìn thấy sau khi đã phát hành** là cách
# `0.1.0-rc.2` lên npm với một trang trống. Khai thẳng ra, để check_package.py
# kiểm nó bằng đúng phép kiểm đang dùng cho mọi file khác.
#
# Giấy phép thì ngược lại: npm chỉ tự thêm `LICENSE` và `LICENSE.*`, không thêm
# `LICENSE-MIT`, nên không kể tên là gói lên chợ không có giấy phép nào.
pkg["files"] = sorted(set(pkg.get("files", []) + ["node.mjs", "README.md", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE-THIRD-PARTY.txt"]))

# Từ khoá: crates.io cho tối đa 5, npm không giới hạn. Gói npm chịu chung cái
# trần ấy vì wasm-pack chép thẳng `keywords` của Cargo.toml sang — nên ở đây nó
# được thêm mấy chữ người đi tìm thật sẽ gõ, mà không phải hy sinh chữ nào bên
# crates.io.
pkg["keywords"] = sorted(set(pkg.get("keywords", []) + [
    "anonymization",
    "cccd",
    "gdpr",
    "personal-data",
    "pii-detection",
]))
pkg["exports"] = {
    ".": {
        "node": {"types": "./vietpii.d.ts", "import": "./node.mjs"},
        "default": {"types": "./vietpii.d.ts", "import": "./vietpii.js"},
    },
    # Người dùng Node nào muốn tự nạp byte vẫn với tới được file .wasm.
    "./vietpii_bg.wasm": "./vietpii_bg.wasm",
    "./package.json": "./package.json",
}

with open("pkg/package.json", "w", encoding="utf-8") as f:
    json.dump(pkg, f, indent=2, ensure_ascii=False)
    f.write("\n")
PATCH

# wasm-bindgen sinh `[Symbol.dispose](): void` trong .d.ts nhưng không khai thư
# viện chứa Symbol.dispose. Hệ quả: ai biên dịch với target dưới `esnext` và
# `skipLibCheck: false` — vốn là MẶC ĐỊNH của tsc — ăn TS2550 từ chính gói này,
# không phải từ mã của họ. Phát hiện khi kiểm rc.3 cài thật từ npm.
#
# Một directive tự khai là đủ, và nó làm file độc lập với cấu hình người dùng
# thay vì bắt họ sửa tsconfig theo mình.
python3 - <<'DTS'
import pathlib

ref = '/// <reference lib="esnext.disposable" />'
p = pathlib.Path("pkg/vietpii.d.ts")
body = p.read_text(encoding="utf-8")
if "Symbol.dispose" in body and ref not in body:
    p.write_text(f"{ref}\n{body}", encoding="utf-8")
    print(f"đã thêm: {ref}")
DTS

echo
echo "kích thước:"
ls -lh pkg/*.wasm pkg/*.js | awk '{printf "  %-28s %s\n", $9, $5}'
