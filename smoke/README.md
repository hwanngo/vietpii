# Smoke test: kiểm những gói đã phát hành

Bốn project nhỏ, mỗi project lấy vietpii từ một chợ bằng **đúng lệnh cài mà
README của kho bảo người ta gõ**.

```bash
just smoke              # bốn binding
just smoke --with-cli   # thêm CLI (biên dịch lâu, vài phút)
```

## Vì sao cần, khi kho đã có hơn 300 test

Mọi test kia chạy **trong cây mã nguồn**, nên chúng luôn có mã nguồn để dựa
vào. Có một lớp lỗi chúng không thể thấy:

- một gói thiếu file (wheel không kèm `.so`, gói npm không kèm `.wasm`),
- một thư viện native nằm sai đường dẫn mà runtime đi tìm,
- một lệnh cài trong tài liệu đã hỏng (`cargo install` không giải nổi
  prerelease — đã xảy ra thật),
- một gói dựng cho sai nền tảng.

Những lỗi ấy chỉ lộ ra ở phía người dùng, sau khi phát hành. Bài test này mua
đúng chúng, và chỉ chúng.

## Các thư mục này là khung, không phải project đầy đủ

Không project nào **khai** vietpii trong manifest của nó, vì chính việc thêm
nó là thứ đang được kiểm. `run-all.sh` chép khung sang `.work/`, chạy
`cargo add` / `pip install` / `npm install` / `go get` ở đó, rồi chạy. Mỗi lần
chạy dựng lại từ đầu, và `.work/` bị git bỏ qua.

Nghĩa là bài test luôn đo **bản mới nhất đang phát hành**, không phải một bản
ghim rồi mục đi.

| Thư mục | Chợ | Lệnh được kiểm |
|---|---|---|
| `rust-app` | crates.io | `cargo add vietpii` |
| `python-app` | PyPI | `pip install vietpii` |
| `node-app` | npm | `npm install vietpii-wasm` |
| `go-app` | kho Go | `go get github.com/hwanngo/vietpii/bindings/go` |

Ruby và .NET chưa có mặt ở đây vì chưa lên chợ nào; chúng đã được CI kiểm từ
cây mã nguồn.

## Vì sao không có job CI

Bài này đo các chợ, không đo PR. Chạy ở mỗi PR thì nó kiểm bản RC đang phát
hành chứ không kiểm mã nguồn trong PR — một cổng hoặc luôn xanh (vô dụng) hoặc
luôn đỏ ngay sau khi bump version (phiền, rồi bị tắt). Chỗ đúng của nó là chạy
tay **sau mỗi lần phát hành**.

## Hai chỗ không chạy thẳng được

**Node.** Gói npm 0.1.0-rc.2 dựng theo `--target web`, nên `await init()` trần
đi `fetch` file `.wasm` qua URL tương đối — hợp trình duyệt và bundler, không
hợp Node chạy thẳng. `node-app/main.mjs` tự đọc byte rồi đưa vào.

Trong cây mã nguồn thì đã sửa: gói giờ có nhánh `exports.node` trỏ vào
`node.mjs`, nên chỉ cần `import`. Nhưng bài test này đo **chợ**, nên
`node-app/main.mjs` chỉ được rút gọn sau khi bản mới lên npm — rút sớm thì nó
đỏ, và đỏ vì một lý do chẳng liên quan gì tới gói đang phát hành.

**Go.** `go get` lấy được mã nguồn, nhưng cgo cần một thư viện tĩnh và
`bindings/go/lib` trong module cache là **chỉ đọc**, nên `build.sh` không có
chỗ đặt file. `run-all.sh` dựng `libvietpii_ffi.a` từ kho rồi trỏ
`CGO_LDFLAGS` vào. Linker cảnh báo thư mục `lib` không tồn tại — vô hại,
đường `-L` đứng trước và tìm thấy thư viện.

Cả hai đã được ghi trong `crates/vietpii-wasm/README.md` và
`bindings/go/README.md`.
