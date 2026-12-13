"""Kiểm thư viện native nằm đúng chỗ trong gói NuGet.

`dotnet pack` không chạy test, nên nó hỏng theo kiểu riêng: gói dựng xong,
cài được, rồi tới lúc chạy mới ném DllNotFoundException vì thư viện native
nằm sai đường dẫn. NuGet chỉ nạp nó từ đúng `runtimes/<rid>/native/`.

Dùng: python3 check_package.py <thư-mục-nupkg> <đường-dẫn-phải-có>
"""

import glob
import sys
import zipfile


def main(argv: list[str]) -> int:
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2

    folder, wanted = argv[1], argv[2]
    packages = sorted(glob.glob(f"{folder}/*.nupkg"))
    if not packages:
        print(f"::error::không có .nupkg nào trong {folder}", file=sys.stderr)
        return 1

    package = packages[0]
    with zipfile.ZipFile(package) as archive:
        names = archive.namelist()

    for name in sorted(names):
        print(f"  {name}")

    if wanted not in names:
        print(f"::error::{wanted} không có trong {package}", file=sys.stderr)
        return 1

    print(f"ok: {wanted} có trong {package}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
