# Nhật ký thay đổi

> **In English:** this file follows [Keep a Changelog](https://keepachangelog.com)
> and [Semantic Versioning](https://semver.org). Entries are written in
> Vietnamese.

Theo [Keep a Changelog](https://keepachangelog.com/vi/1.1.0/) và
[Semantic Versioning](https://semver.org/lang/vi/).

## [Chưa phát hành]

### Sửa

- **`restore_in("")` ở gem Ruby không còn nhả ra văn bản gốc.** Tầng C ABI coi
  độ dài 0 là "khôi phục chính văn bản đã che", nên một câu trả lời rỗng của mô
  hình đưa vào `restore_in` sẽ trả về toàn bộ văn bản gốc kèm dữ liệu cá nhân
  thật — đúng chỗ người gọi đang chờ một chuỗi rỗng. Go, Java và .NET đã chặn từ
  trước; Ruby là binding cuối cùng còn hở, và `0.1.0-rc.3` đã lên RubyGems kèm
  lỗ ấy. `restore` vẫn dùng sentinel, vì đó là việc duy nhất nó làm.
- **`vietpii.d.ts` tự biên dịch được.** wasm-bindgen sinh
  `[Symbol.dispose](): void` nhưng không khai thư viện chứa `Symbol.dispose`,
  nên `tsc` với `skipLibCheck: false` — mặc định của chính tsc — và target dưới
  `esnext` báo TS2550 *trong file của gói*, không phải trong mã người dùng.
  `build.sh` nay chèn `/// <reference lib="esnext.disposable" />`, và
  `ci/check_package.py` chặn nếu nó biến mất. Lỗi này có trong `0.1.0-rc.3`; chỉ
  lộ ra khi cài gói thật từ npm, bản dựng tại máy không thấy.

### Đổi

- `smoke/node-app` nay cài `vietpii-wasm@next` và nạp gói bằng một dòng
  `import`. Trước đây nó tự đọc byte .wasm để bù cho bản rc.2 chưa có
  `node.mjs`; rc.3 có rồi, nên cách nạp thủ công không còn đo đúng thứ cần đo.

## [0.1.0-rc.3]

Hai binding mới và một gói Python mới, nên vẫn là `rc`: đường ống phát hành
chưa từng đẩy `vietpii-llm` lên PyPI lần nào, và cách đóng gói npm vừa đổi.

### Thêm

- **Binding Ruby** qua C ABI (gem `ffi`): phát hiện, che, khôi phục. Layout
  struct được kiểm ngay lúc `require`, không đợi tới lời gọi đầu tiên.
- **Binding .NET** qua C ABI (P/Invoke, .NET 8+): offset UTF-16, hàng rào
  layout chạy trước lời gọi native đầu tiên, có `redact`/`restore`.
- **`vietpii-llm` thành gói PyPI riêng**, tách khỏi `vietpii`.
- **Gem lên RubyGems**, năm bản platform (linux và macOS trên x86-64 lẫn arm64,
  Windows x64) cộng một bản chung không nhúng thư viện, cho nền tảng ngoài danh
  sách. Phải nhiều gem vì gem tìm `vendor/` ở một đường dẫn cố định không có
  hậu tố kiến trúc, nên một gem không mang nổi năm thư viện.
- `.nupkg` đính kèm ở Releases, mang thư viện cho cả năm RID. **Chưa** lên
  NuGet: tài liệu của NuGet không khẳng định trusted publishing tạo được một
  package ID chưa tồn tại, và đó là thứ duy nhất chưa dựng xong — không để nó
  chặn sáu chợ còn lại.
- `smoke/` — bốn project tiêu thụ chạy đúng lệnh cài mà README ghi, để kiểm
  thứ người dùng tải về chứ không phải cây mã nguồn (`just smoke`).

### Sửa

- **Gói npm chạy được trong Node.** `--target web` giải file wasm thành URL
  `file:` rồi `fetch`, mà undici từ chối với `Error: not implemented... yet...`
  — kể cả trên Node 26, và lỗi nói về `fetch` chứ không nhắc gì tới wasm. Gói
  giờ có `node.mjs` sau một nhánh `exports`, đọc byte bằng `fs`. Trình duyệt và
  bundler vẫn đi nhánh cũ.
- **TypeScript kiểm kiểu thật.** `analyze`, `redact`, `describeEntities` và
  `restore` từng trả `any`, nên `Finding` và `Redaction` chỉ để đọc cho vui:
  `tsc --strict` nuốt gọn cả tên trường sai lẫn `f.entity.toFixed(2)` trên một
  `string`. Giờ chúng mang kiểu thật.
- Lệnh dựng gói npm từng bị chép ra bốn nơi (`build.sh`, `justfile`, `ci.yml`,
  `release.yml`). Khi `build.sh` học thêm việc, ba nơi kia lặng lẽ dựng ra gói
  thiếu — và `release.yml` là nơi phát hành. Cả bốn gọi chung một script, cộng
  hai hàng rào kiểm lại kết quả.
- `restore_in("")` trong binding .NET từng trả về nguyên văn bản gốc kèm PII
  thật: tầng C coi `text_len == 0` là sentinel "khôi phục chính văn bản đã
  che". Go đã chặn từ trước; **Ruby thì chưa** (xem `docs/bindings.md`).

### Tài liệu

- README có mục dùng cho Ruby và .NET; trước đó cả hai có trong sơ đồ nhưng
  không có ví dụ nào.
- Rustdoc công khai dẫn bằng tiếng Anh, tiếng Việt nằm dưới.

## [0.1.0-rc.2]

Giống hệt 0.1.0-rc.1 về mã nguồn; không sửa một dòng nào.

Số này sinh ra từ một chẩn đoán sai trong lúc đưa gói wasm lên npm. Lần publish
đầu dừng ở cửa 2FA, và ở thời điểm tra cứu thì `npm stage list` trả rỗng còn npm
báo `409 Cannot stage previously published version` — hai tín hiệu cùng dẫn tới
kết luận rằng số `0.1.0-rc.1` đã bị tiêu. Thực tế bản đó chỉ đang *chờ duyệt*, và
nó lên sóng vài phút sau. Khi phát hiện ra thì rc.2 đã nâng xong và đẩy đi, nên
giữ luôn thay vì lùi lại — rc.2 là phiên bản đi tới mọi chợ.

Hệ quả còn thấy được trên npm: `vietpii-wasm@0.1.0-rc.1` vẫn công khai, bên cạnh
placeholder `0.0.0-stage` mà staged publishing tạo ra để giữ tên gói.

## [0.1.0-rc.1]

Bản thử đầu tiên. Chưa có gì trên registry nào, nên không có gì để so với bản
trước.

Vì sao là `rc` chứ không phải `0.1.0`: một số phiên bản đã dùng là mất vĩnh viễn
ở cả bốn chợ (Maven Central không bao giờ cho gỡ, crates.io chỉ `yank`, PyPI
không cho dùng lại số, proxy của Go cache vĩnh viễn), mà đường ống phát hành này
chưa từng chạy thật lần nào. Bản `rc` để đổi lấy quyền sai một lần.

Trên npm nó mang thẻ `next`, không phải `latest`, nên `npm i vietpii-wasm` vẫn
chưa kéo về bản này.

Nội dung dưới đây là nội dung dự kiến của `0.1.0`.

### Thêm

- Phát hiện **19 loại thực thể** PII tiếng Việt, 17 trong bộ che mặc định.
  `COMPANY_TAX_ID` và `URL` được nhận nhưng không che, vì không phải PII cá nhân.
- Năm cách che: `label`, `remove`, `mask`, `hash`, `pseudonymize`. Riêng
  `pseudonymize` **khôi phục được** qua bảng ánh xạ.
- Kiểm tra cấu trúc thay vì chỉ khớp mẫu: mã tỉnh và thế kỷ/giới tính của CCCD
  theo Phụ lục I TT 17/2024, Luhn cho thẻ ngân hàng và IMEI, quy hoạch kho số
  cho đầu số di động.
- `vietpii-cli`: `analyze`, `redact`, `restore`, `entities`. Binary tên `vietpii`.
- `vietpii-llm`: nguồn phụ trợ gọi một LLM **chạy trên máy** (chỉ loopback,
  không TLS), tắt theo mặc định.
- Binding: Python (PyO3, nhả GIL), WebAssembly (wasm-pack), Java (Panama), Go
  (cgo). Tất cả đi qua một tầng C ABI chung, `vietpii-ffi`.
- Lõi `#![forbid(unsafe_code)]`. `unsafe` chỉ có trong `vietpii-ffi`, và crate đó
  có job `miri` riêng trong CI.

### Chưa làm, nói rõ từ đầu

- **Recall chưa đầy đủ.** Trên bộ viết tay, `PERSONAL_TAX_ID` 0,455 ·
  `SOCIAL_INSURANCE` 0,538 · `DRIVER_LICENSE` 0,571 · `OLD_ID_CARD` 0,625. Công
  cụ **bỏ sót**, nên đừng dùng nó như một đảm bảo tuân thủ.
- Thông lượng 32 MB/s một nhân, dưới mục tiêu thiết kế 50 MB/s.
- Đỉnh bộ nhớ khoảng 40 lần kích thước đầu vào: cắt nhỏ tài liệu rất lớn.
- **Binding Go cần dựng tay** (`bindings/go/build.sh`); `go get` một mình không
  đủ vì cgo phải link một thư viện native.
- **Binding Java chưa lên Maven Central.** CI dựng sẵn jar đủ nền tảng và đính
  vào GitHub Release; muốn dùng thì tải từ đó.
- `decode_percent_encoding` mới có ở Rust và CLI, chưa lộ qua C ABI, nên các
  binding chưa có. Thêm trường vào struct options là thay đổi **phá vỡ ABI**, để
  dành cho một bản sau.

[Chưa phát hành]: https://github.com/hwanngo/vietpii/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/hwanngo/vietpii/releases/tag/v0.1.0
