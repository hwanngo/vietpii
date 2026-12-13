#!/usr/bin/env bash
# Đẩy các gem lên RubyGems, platform trước, bản chung sau cùng.
#
# Thứ tự có lý do. RubyGems không có đẩy-nguyên-khối: sáu lần `gem push` là sáu
# giao dịch, và một cái hỏng giữa chừng để lại những cái trước đã lên. Nếu bản
# chung lên trước rồi các bản platform hỏng, người dùng `gem install vietpii`
# nhận bản không nhúng thư viện và chết lúc `require`. Ngược lại — platform lên,
# bản chung hỏng — thì mọi nền tảng trong danh sách vẫn dùng được bình thường.
# Nên bản chung đi cuối.
#
# Không dựa vào thứ tự của glob: `-` sắp trước `.` nên `*.gem` TÌNH CỜ cho đúng
# thứ tự này, nhưng đó là trùng hợp, không phải điều đã nói ra.
#
# Dùng: ci/push_gems.sh <thư-mục-chứa-gem>
set -euo pipefail

dir="${1:?thiếu thư mục chứa gem}"
shopt -s nullglob
all=("$dir"/*.gem)
[ ${#all[@]} -gt 0 ] || { echo "::error::không có .gem nào trong $dir"; exit 1; }

platform=()
generic=()
for g in "${all[@]}"; do
  # Hỏi chính gem xem nó dành cho nền tảng nào, thay vì đoán từ tên file.
  plat=$(ruby -e 'require "rubygems/package"; print Gem::Package.new(ARGV[0]).spec.platform.to_s' "$g")
  if [ "$plat" = "ruby" ]; then generic+=("$g"); else platform+=("$g"); fi
done

[ ${#platform[@]} -gt 0 ] || { echo "::error::không có gem platform nào"; exit 1; }

for g in "${platform[@]}" "${generic[@]}"; do
  echo "== gem push $(basename "$g")"
  gem push "$g"
done

echo "đã đẩy ${#platform[@]} gem platform + ${#generic[@]} bản chung"
