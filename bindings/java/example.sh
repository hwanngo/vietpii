#!/usr/bin/env bash
# Chạy ví dụ trong src/test/java.
#
# Dùng toạ độ đầy đủ của exec-maven-plugin thay vì tiền tố `exec:`: tiền tố cần
# metadata nhóm plugin tải về từ repository, nên nó không chạy được offline.
set -euo pipefail
cd "$(dirname "$0")"
[ -d src/main/resources/vietpii/native ] || ./build.sh
exec mvn -q test-compile org.codehaus.mojo:exec-maven-plugin:3.5.0:java "$@"
