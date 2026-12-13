// Tiêu thụ `vietpii-wasm` lấy từ npm.
//
// Một dòng `import`, không nạp byte thủ công: từ 0.1.0-rc.3 gói có `node.mjs`
// và một nhánh `exports.node` trỏ vào đó, nên Node nạp được thẳng. Trước rc.3
// thì không — `init()` của bản `--target web` đi fetch file .wasm bằng URL
// tương đối, việc Node chạy thẳng không làm được — và file này từng phải tự đọc
// byte để bù. Đó chính là thứ rc.3 sửa, nên nếu nó hỏng trở lại, bài này hỏng.
import { analyze, redact, restore, version } from "vietpii-wasm";

console.log("--- gói vietpii-wasm lấy từ npm ---");
console.log("version:", version());

const text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901";
for (const f of analyze(text)) {
  // JS đếm theo UTF-16, nên charStart/charEnd là cặp dùng với slice(). Giữ phép
  // so này: lõi đếm theo byte, nên một lỗi quy đổi sẽ lệch ngay ở tiếng Việt.
  const sliced = text.slice(f.charStart, f.charEnd);
  if (sliced !== f.text) throw new Error(`offset lệch: ${sliced} != ${f.text}`);
  console.log(
    `${f.entity.padEnd(12)} ${f.score.toFixed(2)} ${JSON.stringify(f.text)} slice=${JSON.stringify(sliced)} khop=${sliced === f.text}`,
  );
}

const r = redact("Gọi 0912345678 hoặc 0987654321", "pseudonymize");
console.log("che      :", r.text);
const back = restore(r.text, r.mapping);
console.log("khôi phục:", back);
if (back !== "Gọi 0912345678 hoặc 0987654321") throw new Error("khôi phục sai");
console.log("OK");
