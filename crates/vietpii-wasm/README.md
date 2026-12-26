<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii-wasm

> **In English:** detect and redact Vietnamese personal data (PII) in the
> browser — national ID, tax ID, phone, bank card, licence plate, person names,
> addresses and 12 more. The Rust core compiled to WebAssembly: rules only, no
> model download, no network call, nothing kept between calls. The documentation
> below is in Vietnamese, the language of the data this library is built for.

Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt, **chạy hẳn trong
trình duyệt**. Lõi viết bằng Rust, biên dịch sang WebAssembly.

Văn bản không rời khỏi máy người dùng: thư viện không gọi mạng, không tải mô
hình, không giữ trạng thái giữa các lần gọi. Đó cũng là lý do bản wasm tồn tại —
che PII *trước* khi dữ liệu kịp đi đâu.

Thư viện **kỹ thuật**, không phải tư vấn pháp lý. Dùng nó không tự làm hệ thống
của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.

## Cài

```bash
npm i vietpii-wasm
```

## Dùng

Gói dựng theo `--target web`, nên **phải `await init()` trước đã**. Bỏ bước này
thì mọi lời gọi ném lỗi về con trỏ null, không phải lỗi nói rõ nguyên nhân.

```js
import init, { analyze, redact, restore } from "vietpii-wasm";

await init();

const text = "Chị Nguyễn Thị Hà, SĐT 0912345678";

for (const f of analyze(text)) {
  console.log(f.entity, f.charStart, f.charEnd, f.text, f.score);
}
// PERSON 4 17 Nguyễn Thị Hà 0.82
// PHONE 23 33 0912345678 1.00
```

### Trong Node thì không cần `init`

```ts
import { analyze, redact, restore, type Finding } from "vietpii-wasm";

const text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678";
for (const f of analyze(text)) {
  console.log(f.entity, text.slice(f.charStart, f.charEnd));
}
```

Gói khai `exports` với một nhánh `node` trỏ vào `node.mjs`, và file ấy đọc byte
`.wasm` bằng `fs` rồi nạp sẵn trong một top-level await. Trình duyệt và bundler
đi nhánh `default`, tức `vietpii.js` như cũ, nên vẫn phải `await init()` ở đó.

Code viết cho trình duyệt chạy nguyên xi trong Node: `node.mjs` xuất lại chính
`init` thật, và `__wbg_init` mở đầu bằng `if (wasm !== undefined) return wasm;`
nên lần gọi thứ hai là no-op.

Vì sao phải có nhánh riêng: `--target web` giải file wasm thành một URL `file:`
rồi `fetch` nó, mà undici trả thẳng `Error: not implemented... yet...` — kể cả
trên Node 26. Lỗi nói về `fetch`, không nhắc gì tới wasm, nên nguyên nhân không
lộ ra.

### TypeScript: kiểu đã được kiểm thật

`analyze`, `redact`, `describeEntities` và `restore` từng trả `any`, nên các
interface dưới đây chỉ để đọc cho vui: `tsc --strict` nuốt gọn cả
`f.khongCoTruongNay` lẫn `f.entity.toFixed(2)` (`entity` là `string`). Giờ chúng
mang `unchecked_return_type`, nên `tsc` bắt đúng ba lỗi ấy.

### Dùng `charStart`/`charEnd`, đừng dùng `start`/`end`

Mỗi `Finding` mang **hai hệ toạ độ**, và chọn nhầm là hỏng âm thầm với mọi chữ
có dấu:

| trường | đơn vị | dùng khi |
|---|---|---|
| `start`, `end` | byte UTF-8 | đối chiếu với Rust, Go, hoặc bản Python |
| `charStart`, `charEnd` | mã UTF-16 | **mọi thứ trong JavaScript** |

`String.prototype.slice` của JavaScript đếm theo đơn vị mã UTF-16, còn lõi Rust
đếm theo byte. "Nguyễn" dài 6 ký tự nhưng chiếm 9 byte, nên `text.slice(f.start,
f.end)` sẽ cắt lệch — thường là vào giữa một ký tự.

```js
const f = analyze(text)[0];        // PERSON: char 4..17, byte 6..24

text.slice(f.charStart, f.charEnd);
// 'Nguyễn Thị Hà'        ✅

text.slice(f.start, f.end);
// 'uyễn Thị Hà, SĐT 0'   ❌
```

Để ý kết quả sai: nó không lệch nhẹ mà **trượt hẳn sang chỗ khác** — mất hai ký
tự đầu và nuốt thêm cả số điện thoại. Lỗi kiểu này không làm chương trình chết,
nó chỉ âm thầm che nhầm chỗ.

### Che và khôi phục

```js
const r = redact(text);
r.text;              // 'Chị <PERSON_1>, SĐT <PHONE_1>'
r.fullyReversible;   // true
restore(r.text, r.mapping);
// 'Chị Nguyễn Thị Hà, SĐT 0912345678'
```

`restore` nhận thẳng bảng ánh xạ, không cần giữ đối tượng gốc — nên khôi phục
được ở một lần tải trang khác, miễn là bạn còn `r.mapping`. Cũng vì thế mà
**bảng ánh xạ là dữ liệu nhạy cảm**: nó chứa nguyên giá trị thật.

Trả giá trị thật vào một câu trả lời do LLM sinh ra:

```js
restore("Đã gọi <PHONE_1> cho <PERSON_1>.", r.mapping);
// 'Đã gọi 0912345678 cho Nguyễn Thị Hà.'
```

### Năm cách che

```js
redact(text, "pseudonymize");  // <PHONE_1>       mặc định, khôi phục được
redact(text, "label");         // <PHONE>
redact(text, "remove");        // xoá hẳn
redact(text, "mask");          // ******5678
redact(text, "hash");          // <PHONE:40355388>  cần key, xem Engine
```

Chỉ `pseudonymize` khôi phục được. `mask` và `hash` **một chiều** —
`fullyReversible` sẽ là `false`.

### Chỉnh engine

```js
import init, { Engine } from "vietpii-wasm";
await init();

const e = new Engine({
  entities: ["PHONE", "EMAIL", "NATIONAL_ID"],  // bỏ trống = bộ mặc định
  threshold: 0.6,                               // mặc định 0.40
  allowList: ["1900 1234"],                     // không bao giờ che
});

e.analyze(text);
e.redact(text, "hash", "khoá-hmac-của-bạn");
e.entities;   // những thực thể engine này đang bật
e.free();     // xem mục dưới
```

Thư viện nhận **20 loại thực thể**, trong đó **18 loại bật sẵn**. Hai loại còn
lại phải xin rõ ràng qua `entities`. Danh sách đầy đủ kèm mô tả và mức nhạy cảm:

```js
import { describeEntities } from "vietpii-wasm";
describeEntities();
```

### Giải phóng bộ nhớ

`Engine` giữ bộ nhớ bên phía WebAssembly, mà bộ thu gom rác của JavaScript
**không** với tới được. Tạo engine trong một vòng lặp rồi quên gọi `free()` là
rò rỉ bộ nhớ thật.

```js
using e = new Engine();   // tự free khi ra khỏi scope
```

Cú pháp `using` cần môi trường có `Symbol.dispose`. Nơi chưa có thì gọi tay:

```js
const e = new Engine();
try { e.analyze(text); } finally { e.free(); }
```

Các hàm rời (`analyze`, `redact`, `restore`) dùng engine mặc định dựng sẵn, nên
không phải giải phóng gì.

## Giới hạn nên biết trước

Đây là bộ nhận dạng **theo luật**, không phải mô hình. Nó mạnh ở những thứ có
cấu trúc — số căn cước, mã số thuế, số điện thoại, biển số, thẻ ngân hàng — và
yếu hơn hẳn ở tên người và địa chỉ, nơi ngữ cảnh mới quyết định.

Vài loại còn **bỏ sót** nhiều. Đây là **recall trên bộ viết tay**: mã số thuế cá
nhân 0,625 · CMND cũ 0,625 · bảo hiểm xã hội 0,769 · hộ chiếu 0,778 · giấy phép
lái xe 0,857 · mã thiết bị 0,875. Đừng dựng quy trình tự động không ai kiểm
lên riêng những loại này.

Trên dữ liệu tự sinh cùng những loại ấy đều đạt đúng 1,000 — nhưng con số đó nói tốt
hơn thực tế, vì bộ sinh dùng chính từ điển của bộ nhận. Lấy bộ viết tay làm mốc.

## Tài liệu

Mã nguồn, kiến trúc, cách đo chất lượng và các binding khác (Rust, Python, CLI,
Go, Java): <https://github.com/hwanngo/vietpii>

## Giấy phép

MIT hoặc Apache-2.0, tuỳ bạn chọn.
