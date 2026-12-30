<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii

Phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt.

```toml
[dependencies]
vietpii = "0.1"
```

```rust
use vietpii::{Engine, Operator};

let engine = Engine::rules_only();

for f in engine.analyze("Anh Nguyễn Văn An, CCCD 001199012345") {
    println!("{} {:?} {:.2}", f.entity.label(), f.text, f.score);
}

let out = engine.redact("Gọi 0912345678 cho anh An", &Operator::default());
assert_eq!(out.text, "Gọi <PHONE_1> cho anh An");
assert_eq!(out.restore(), "Gọi 0912345678 cho anh An");
```

> **Công cụ kỹ thuật, không phải tư vấn pháp lý.** Dùng vietpii không tự làm hệ
> thống của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.

## Nhận ra

**20 loại**, 18 trong bộ che mặc định:

Số định danh cá nhân (CCCD) · mã số thuế cá nhân và doanh nghiệp · CMND 9 số ·
hộ chiếu · giấy phép lái xe · bảo hiểm xã hội · bảo hiểm y tế · ngày sinh ·
điện thoại · email · URL · IPv4 và IPv6 · số thẻ ngân hàng · số tài khoản · mã thiết bị
(IMEI/MAC) · biển số xe · tên người · địa chỉ · toạ độ vị trí.

`URL` và `COMPANY_TAX_ID` được nhận nhưng **không che**: chúng không phải dữ
liệu cá nhân.

Mặc định chạy **không cần mô hình nào**: khởi động 0,3 µs, dùng được trong
WebAssembly.

| | dữ liệu sinh (46 274 nhãn) | **bộ viết tay** (553 nhãn) |
|---|---:|---:|
| micro F1 | 0,996 | **0,955** |
| `PERSON` F1 | 0,989 | **0,956** |
| `ADDRESS` F1 | 0,999 | **0,956** |

Lấy bộ viết tay làm mốc; dữ liệu sinh nói tốt hơn thực tế vì bộ sinh dùng chính
từ điển của bộ nhận. Chi tiết: `docs/evaluation.md`.

## Feature

| Feature | Mặc định | Tác dụng |
|---|:--:|---|
| `serde` | — | `Serialize`/`Deserialize` cho kết quả |
| `parallel` | — | `analyze_batch` chạy song song bằng rayon |
| `ner` | — | nhận dạng bằng mô hình ONNX (cần libonnxruntime) |

Nguồn mô hình nối vào qua trait công khai `NerEngine`. Ngoài bản ONNX trong lõi,
crate riêng `vietpii-llm` có bản gọi LLM trên máy hoặc mạng nội bộ.

## Tùy chọn đáng biết

```rust
let engine = Engine::builder()
    .threshold(0.40)                     // ngưỡng điểm, mặc định DEFAULT_THRESHOLD
    .decode_percent_encoding(true)       // giải %20 và %E1%BA%A7 trước khi quét
    .build()?;
```

`decode_percent_encoding` **mặc định tắt**, vì một dấu `%` trong văn bản thường
không phải escape. Khi bật, span của kết quả vẫn trỏ vào văn bản **gốc** (bản còn
mã hóa), nên che một kết quả sẽ thay cả chuỗi `%E1%BA%A7`.

## Offset

Mọi offset tính theo **byte UTF-8** của văn bản gốc, kể cả khi engine tìm trên
bản đã bỏ dấu. `&text[f.start..f.end] == f.text` luôn đúng — bất biến này được
unit test, property test và fuzz cùng canh.

## Giấy phép

MIT **hoặc** Apache-2.0.
