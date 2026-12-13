#!/usr/bin/env bash
# Chạy maven, thử lại CHỈ khi hỏng vì không tải được artifact.
#
# Vì sao cần: `cache: maven` của setup-java khoá theo hash `pom.xml`, mà mọi lần
# phát hành đều bơm version trong `pom.xml` — nên cache trượt đúng ở lần chạy
# phát hành, buộc tải nguội toàn bộ plugin từ Central. rc.3 chết đúng như vậy
# với `status code: 429, Too Many Requests`.
#
# Vì sao không thử lại mọi lỗi: một bài test hỏng thì thử lại ba lần chỉ làm
# chậm phản hồi thêm 90 giây rồi vẫn hỏng. Nên lọc theo dấu hiệu của tầng mạng
# và trả về ngay với mọi lỗi khác.
#
# Dùng: ci/mvn_retry.sh <tham số cho mvn...>
set -uo pipefail

# 5 lần, nghỉ 30/60/120/240 giây — tổng 7,5 phút. Ba lần trong 90 giây là không
# đủ: Central đã trả 429 suốt cả ba lần ở hai lần chạy liên tiếp. Số này chỉ cần
# đủ cho LẦN ĐẦU với một khoá cache mới; sau khi repo được lưu đầy đủ thì job
# không còn chạm tới Central nữa.
attempts=5
log=$(mktemp)
trap 'rm -f "$log"' EXIT

for attempt in $(seq 1 "$attempts"); do
  mvn -B -Dmaven.wagon.http.retryHandler.count=3 "$@" 2>&1 | tee "$log"
  rc=${PIPESTATUS[0]}
  [ "$rc" -eq 0 ] && exit 0

  if ! grep -qE "Could not transfer artifact|Too Many Requests|Connection (reset|timed out)|Could not resolve dependencies|PluginResolutionException" "$log"; then
    echo "::error::mvn hỏng vì lý do KHÔNG phải mạng — không thử lại"
    exit "$rc"
  fi

  if [ "$attempt" -lt "$attempts" ]; then
    wait=$((30 * (1 << (attempt - 1))))
    echo "::warning::mvn hỏng lần $attempt vì tải artifact; đợi ${wait}s rồi thử lại"
    sleep "$wait"
  fi
done

echo "::error::mvn hỏng vì mạng cả $attempts lần"
exit 1
