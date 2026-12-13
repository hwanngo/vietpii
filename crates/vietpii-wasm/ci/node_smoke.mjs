// Gói npm phải chạy được trong Node bằng một lệnh `import`, không `init`.
//
// check_package.py kiểm cấu trúc; bài này kiểm nó CHẠY. Hai thứ khác nhau:
// bản đồ `exports` có thể đúng hình mà `node.mjs` vẫn chết lúc nạp.
import assert from "node:assert/strict";
import { analyze, redact, restore, version } from "../pkg/node.mjs";

const text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678";

const found = analyze(text);
assert.ok(found.length >= 2, `chờ >=2 thực thể, được ${found.length}`);

// charStart/charEnd là UTF-16: slice phải cắt ra đúng chuỗi mà lõi báo.
for (const f of found) {
  assert.equal(
    text.slice(f.charStart, f.charEnd),
    f.text,
    `offset UTF-16 lệch ở ${f.entity}`,
  );
}

const r = redact("Gọi 0912345678 hoặc 0987654321", "pseudonymize");
assert.equal(r.text, "Gọi <PHONE_1> hoặc <PHONE_2>");
assert.equal(
  restore(r.text, r.mapping),
  "Gọi 0912345678 hoặc 0987654321",
  "khôi phục không trả đúng bản gốc",
);

console.log(`ok · vietpii-wasm ${version()} chạy trong Node, không cần init`);
