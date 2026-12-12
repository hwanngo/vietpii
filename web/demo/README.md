# Demo chạy trong trình duyệt

```bash
./crates/vietpii-wasm/build.sh                      # dựng pkg/
cp crates/vietpii-wasm/pkg/vietpii.js crates/vietpii-wasm/pkg/vietpii_bg.wasm web/demo/pkg/
python3 -m http.server -d web/demo 8080
```

Mở <http://localhost:8080>. Phải phục vụ qua `http://`: nạp module ESM và `.wasm`
từ `file://` bị trình duyệt chặn.

Trang này không có backend. Mọi việc phát hiện chạy trong WebAssembly trên máy
người dùng, nên văn bản dán vào không rời khỏi máy họ — đó là điều một API phía
server không làm được.
