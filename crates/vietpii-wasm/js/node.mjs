// Entry point cho Node. Trình duyệt và bundler KHÔNG đi qua file này.
//
// `wasm-pack --target web` sinh ra một `init()` giải file .wasm thành
// `new URL("vietpii_bg.wasm", import.meta.url)` rồi `fetch` nó. Trong Node đó
// là một URL `file:`, và undici trả thẳng "not implemented... yet..." — lỗi
// nói về fetch, không nói gì tới wasm, nên nguyên nhân không lộ ra.
//
// Ở đây đọc byte bằng fs rồi nạp sẵn, nên người dùng Node `import` là gọi
// được ngay, không cần biết tới `init`.
import { readFile } from "node:fs/promises";
import init from "./vietpii.js";

export * from "./vietpii.js";

// `export *` không mang theo `default`. Giữ lại để code viết cho trình duyệt
// (`await init()`) chạy nguyên xi trong Node: `__wbg_init` mở đầu bằng
// `if (wasm !== undefined) return wasm;` nên lần gọi thứ hai là no-op.
export { default } from "./vietpii.js";

// Top-level await: xong trước khi `import` của người dùng trả về.
await init({
  module_or_path: await readFile(new URL("vietpii_bg.wasm", import.meta.url)),
});
