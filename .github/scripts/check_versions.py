"""Mọi manifest phải cùng một version, và khớp tag khi có tag.

Trước đây bước kiểm chỉ so tag với gói đầu tiên trong `cargo metadata`. Bốn nơi
khác tự ghi version của mình: phụ thuộc nội bộ giữa các crate, pom.xml của Java,
version.rb của Ruby và csproj của .NET. Quên một nơi thì gói ấy lên chợ với số cũ.

Dùng: python3 .github/scripts/check_versions.py [tag]
Không truyền tag (chạy diễn tập) thì chỉ kiểm các manifest có khớp nhau không.
"""

import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]


def find(path: str, pattern: str) -> str:
    match = re.search(pattern, (ROOT / path).read_text(encoding="utf-8"), re.M)
    return match.group(1) if match else "(không tìm thấy)"


def main(argv: list[str]) -> int:
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE,
    ).stdout
    found: list[tuple[str, str]] = []
    for package in json.loads(out)["packages"]:
        name = package["name"]
        found.append((f"crate {name}", package["version"]))
        for dep in package["dependencies"]:
            # `*` là phụ thuộc chỉ có path, không ghi version.
            if dep.get("path") and dep["req"] != "*":
                found.append((f"crate {name} → {dep['name']}", dep["req"].lstrip("^=")))

    # Thẻ <version> đầu tiên sau <artifactId>vietpii</artifactId> là của chính gói.
    found.append(("bindings/java/pom.xml", find(
        "bindings/java/pom.xml",
        r"<artifactId>vietpii</artifactId>\s*<version>([^<]+)</version>")))
    found.append(("bindings/ruby/lib/vietpii/version.rb", find(
        "bindings/ruby/lib/vietpii/version.rb", r'^\s*VERSION = "([^"]+)"')))
    found.append(("bindings/dotnet/src/Vietpii/Vietpii.csproj", find(
        "bindings/dotnet/src/Vietpii/Vietpii.csproj", r"<Version>([^<]+)</Version>")))

    want = argv[1].removeprefix("v") if len(argv) > 1 else found[0][1]
    wrong = 0
    for where, version in found:
        ok = version == want
        wrong += not ok
        print(f"{'ok ' if ok else 'SAI'} {version:<14} {where}")
        if not ok:
            print(f"::error::{where} ghi {version}, cần {want}")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
