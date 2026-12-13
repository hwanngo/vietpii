"""Kiểm thư viện native nằm đúng chỗ trong gói NuGet.

`dotnet pack` không chạy test, nên nó hỏng theo kiểu riêng: gói dựng xong,
cài được, rồi tới lúc chạy mới ném DllNotFoundException vì thư viện native
nằm sai đường dẫn. NuGet chỉ nạp nó từ đúng `runtimes/<rid>/native/`.

Dùng: python3 check_package.py <thư-mục-nupkg> <đường-dẫn-phải-có> [thêm...]

Một đường dẫn là đủ cho CI của binding, nơi mỗi runner chỉ dựng được thư viện
của chính nó. Bản phát hành truyền cả năm RID, vì gói đi ra phải mang đủ.
"""

import glob
import sys
import zipfile

# Windows mặc định cho stdout là cp1252, vốn không mã hoá nổi `đ`, `ư`, `ế`…
# Thông điệp trước đây sống sót là NHỜ MAY: nó chỉ dùng chữ có dấu nằm trong
# cp1252 (`ó`, `ô`), nên đổi một câu thông báo là đủ làm job Windows chết bằng
# UnicodeEncodeError — đã xảy ra đúng như vậy. Ép UTF-8 ở đây, chứ không đặt
# PYTHONIOENCODING trong workflow, để script chạy tay trên Windows cũng đúng.
for stream in (sys.stdout, sys.stderr):
    if hasattr(stream, "reconfigure"):
        stream.reconfigure(encoding="utf-8")


def main(argv: list[str]) -> int:
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2

    folder, wanted = argv[1], argv[2:]
    packages = sorted(glob.glob(f"{folder}/*.nupkg"))
    if not packages:
        print(f"::error::không có .nupkg nào trong {folder}", file=sys.stderr)
        return 1

    package = packages[0]
    with zipfile.ZipFile(package) as archive:
        names = archive.namelist()

    for name in sorted(names):
        print(f"  {name}")

    missing = [w for w in wanted if w not in names]
    for w in missing:
        print(f"::error::{w} không có trong {package}", file=sys.stderr)
    if missing:
        print(f"\nthiếu {len(missing)}/{len(wanted)} đường dẫn", file=sys.stderr)
        return 1

    print(f"ok: đủ {len(wanted)} đường dẫn trong {package}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
