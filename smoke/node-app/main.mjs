// Tiêu thụ `vietpii-wasm` lấy từ npm.
//
// GIỮ NGUYÊN cách nạp thủ công bên dưới: nó phản ánh gói ĐANG phát hành
// (0.1.0-rc.2), vốn chưa có `node.mjs`. Trong cây mã nguồn thì chuyện này đã
// sửa — `exports` có nhánh `node` — nhưng bài smoke test này cố ý đo chợ, nên
// nó chỉ được đổi SAU khi bản mới lên npm. Lúc đó file này rút xuống còn một
// dòng `import`.
//
// Gói dựng với `--target web`, nên `init()` mặc định đi fetch file .wasm bằng
// một URL tương đối — việc đó hợp với trình duyệt và bundler, KHÔNG hợp với
// Node chạy thẳng. Ở Node thì tự đọc byte rồi đưa vào, đúng đường mà
// `InitInput` đã cho phép (BufferSource).
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";
import init, { analyze, redact, restore, version } from "vietpii-wasm";

const require = createRequire(import.meta.url);
const wasmPath = require.resolve("vietpii-wasm/vietpii_bg.wasm");
await init({ module_or_path: await readFile(wasmPath) });

console.log("--- gói vietpii-wasm lấy từ npm ---");
console.log("version:", version());

const text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901";
for (const f of analyze(text)) {
  // JS đếm theo UTF-16, nên charStart/charEnd là cặp dùng với slice().
  const sliced = text.slice(f.charStart, f.charEnd);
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
