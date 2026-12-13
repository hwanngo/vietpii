"""Tiêu thụ gói `vietpii` lấy từ PyPI, không phải từ cây mã nguồn."""

import vietpii

TEXT = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901"

print("--- gói vietpii lấy từ PyPI ---")
for f in vietpii.analyze(TEXT):
    # Python phơi CẢ HAI hệ offset; char_* là hệ của str trong Python.
    sliced = TEXT[f.char_start:f.char_end]
    print(f"{f.entity:<12} {f.score:.2f} {f.text!r} slice={sliced!r} khop={sliced == f.text}")

r = vietpii.redact("Gọi 0912345678 hoặc 0987654321")
print("che      :", r.text)
print("khôi phục:", r.restore_in(r.text))
assert r.restore_in(r.text) == "Gọi 0912345678 hoặc 0987654321"
print("OK")
