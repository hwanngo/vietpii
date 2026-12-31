# Demo chạy trong trình duyệt

Bản trên mạng: <https://hwanngo.github.io/vietpii/demo/>, do `.github/workflows/pages.yml`
dựng lại ở mỗi lần đẩy lên `main`. Chạy tại máy:

```bash
web/demo/build.sh
python3 -m http.server -d web/demo 8080
```

Mở <http://localhost:8080>. Phải phục vụ qua `http://`: nạp module ESM và `.wasm`
từ `file://` bị trình duyệt chặn.

Trang này không có backend. Mọi việc phát hiện chạy trong WebAssembly trên máy
người dùng, nên văn bản dán vào không rời khỏi máy họ — đó là điều một API phía
server không làm được.
