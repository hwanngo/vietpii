#!/usr/bin/env python3
"""Kiểm gói npm mang đủ thứ để chạy được trong Node, không chỉ trình duyệt.

Chạy sau build.sh. Thứ này tách riêng khỏi build.sh để CI kiểm lại được KẾT
QUẢ chứ không chỉ tin rằng script đã chạy.
"""

import json
import sys
from pathlib import Path

PKG = Path(__file__).resolve().parent.parent / "pkg"


def main() -> int:
    errors = []

    manifest = PKG / "package.json"
    if not manifest.is_file():
        print(f"::error::không có {manifest}")
        return 1
    pkg = json.loads(manifest.read_text(encoding="utf-8"))

    for name in ("vietpii.js", "vietpii.d.ts", "vietpii_bg.wasm", "node.mjs",
                 "LICENSE-MIT", "LICENSE-APACHE", "NOTICE-THIRD-PARTY.txt"):
        if not (PKG / name).is_file():
            errors.append(f"thiếu file {name}")
        if name not in pkg.get("files", []):
            errors.append(f"{name} không nằm trong `files`, nên npm sẽ không đóng gói nó")

    # README đứng riêng vì phép kiểm của nó khác: npm đóng gói README **dù
    # `files` không kể tên nó**, nên thiếu ở đây không phải lỗi đóng gói mà là
    # không có file. Và đó đúng là chuyện đã xảy ra: `0.1.0-rc.2` lên npm với
    # một trang trống, thứ không nhìn thấy được từ bản dựng tại máy — chỉ thấy
    # khi mở trang gói trên npmjs.com. Khai tên nó trong `files` là để người đọc
    # `package.json` thấy nó được tính đến, không phải để npm biết.
    readme = PKG / "README.md"
    if not readme.is_file():
        errors.append("thiếu README.md — trang gói trên npm sẽ trống")
    elif len(readme.read_text(encoding="utf-8").split()) < 50:
        errors.append("README.md ngắn bất thường — nhiều khả năng là bản chưa viết")
    elif "README.md" not in pkg.get("files", []):
        errors.append(
            "README.md không nằm trong `files`. npm vẫn đóng gói nó, nên đây không "
            "phải lỗi phát hành — nhưng khai thẳng ra thì ai đọc `package.json` cũng "
            "thấy nó được tính đến"
        )

    exports = pkg.get("exports", {}).get(".", {})
    node = exports.get("node", {})
    default = exports.get("default", {})
    if node.get("import") != "./node.mjs":
        errors.append(f'exports["."].node.import phải là ./node.mjs, đang là {node.get("import")!r}')
    if default.get("import") != "./vietpii.js":
        errors.append(
            "exports[\".\"].default.import phải là ./vietpii.js — nhánh này là đường "
            f'của trình duyệt và bundler, đang là {default.get("import")!r}'
        )

    # `any` ở đây nghĩa là TypeScript thôi kiểm: `f.khongCoTruongNay` biên dịch
    # sạch. Đã xảy ra thật, và các interface trong .d.ts chỉ để trang trí.
    dts = (PKG / "vietpii.d.ts").read_text(encoding="utf-8") if (PKG / "vietpii.d.ts").is_file() else ""
    for sig in (
        "export function analyze(text: string): Finding[];",
        "export function redact(text: string, op?: string | null): Redaction;",
        "export function describeEntities(): EntityInfo[];",
        "export function restore(text: string, mapping: Mapping[]): string;",
    ):
        if sig not in dts:
            errors.append(f"vietpii.d.ts thiếu chữ ký đã gõ kiểu: {sig}")

    # .d.ts phải biên dịch được ở cấu hình MẶC ĐỊNH của người dùng, không chỉ ở
    # cấu hình của chúng ta. wasm-bindgen sinh `[Symbol.dispose]()` mà không khai
    # thư viện chứa nó, nên tsc với `skipLibCheck: false` (mặc định) và target
    # dưới `esnext` báo TS2550 ngay trong file của gói. rc.3 đã phát hành kèm lỗi
    # này; phát hiện khi cài thật từ npm chứ không phải từ bản dựng tại máy.
    if "Symbol.dispose" in dts and '/// <reference lib="esnext.disposable" />' not in dts:
        errors.append(
            "vietpii.d.ts dùng Symbol.dispose nhưng thiếu "
            '`/// <reference lib="esnext.disposable" />`, nên nó không tự biên dịch được'
        )

    for err in errors:
        print(f"::error::{err}")
    if errors:
        print(f"\n{len(errors)} vấn đề trong {PKG}")
        return 1
    print(f"gói ở {PKG} đủ cho cả trình duyệt lẫn Node, và .d.ts đã gõ kiểu")
    return 0


if __name__ == "__main__":
    sys.exit(main())
