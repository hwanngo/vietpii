# vietpii — phát hiện và che dữ liệu cá nhân tiếng Việt

Thư viện mã nguồn mở tìm và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt:
số định danh cá nhân, mã số thuế, số điện thoại, biển số xe, thẻ bảo hiểm y tế,
số tài khoản, toạ độ vị trí, tên và địa chỉ — 20 loại, bằng luật, không cần
mô hình.

Lõi viết bằng Rust. Cùng một lõi phục vụ Rust, dòng lệnh, Python, trình duyệt
(WebAssembly), Go, Ruby, Java và .NET, và dùng được làm recognizer cho
[Presidio](https://microsoft.github.io/presidio/).

**[Dùng thử ngay trong trình duyệt](https://hwanngo.github.io/vietpii/demo/)** — dán một đoạn văn bản và xem
kết quả. Văn bản được xử lý trên máy bạn, không gửi đi đâu.

> **Công cụ kỹ thuật, không phải tư vấn pháp lý.** Dùng vietpii không tự làm hệ
> thống của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15 hay Nghị định
> 356/2025/NĐ-CP. Thư viện giúp bạn tìm và che dữ liệu; phần còn lại là việc của
> bạn và luật sư của bạn.

## Vì sao có nó

Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15 có hiệu lực từ **01/01/2026**. Presidio,
thư viện PII được dùng rộng rãi nhất, không có bộ nhận diện nào cho tiếng Việt:
nó không hiểu số định danh cá nhân, không hiểu mã số thuế hay biển số xe, và
nhận tên người Việt rất kém.

Trên bộ test tổng hợp 5 000 mẫu (đo ở rc.5), ba cấu hình chịu cùng điều kiện:

| | Precision | Recall | F1 |
|---|---:|---:|---:|
| Presidio mặc định | 0,130 | 0,369 | 0,193 |
| Presidio + regex Việt Nam | 0,148 | 0,512 | 0,230 |
| **vietpii** | **0,976** | **0,973** | **0,974** |

## Con số thật, kể cả con số xấu

Bộ tổng hợp nói tốt hơn thực tế, vì bộ sinh dùng chính từ điển của bộ nhận. Con
số đáng tin hơn nằm ở bộ viết tay — 444 mẫu, 553 nhãn, viết bằng tay để cố tình
làm khó:

| | Precision | Recall | F1 |
|---|---:|---:|---:|
| micro | 0,967 | 0,944 | **0,955** |
| macro | — | 0,925 | **0,945** |

Và trên 96 dòng **không chứa PII nào**, precision vẫn **1,000** — nó không báo
bừa để lấy recall.

Mấy loại còn bỏ sót nhiều, nói thẳng ra đây (recall trên bộ viết tay): mã số
thuế cá nhân 0,625 · bảo hiểm xã hội 0,846 · giấy phép lái xe 0,857 · hộ
chiếu 0,889. Phần lớn số bỏ sót là những ca mà văn bản không có từ
khóa nào bên cạnh con số, và dải chữ số thì trùng với dải của loại khác — xem [Đo chất lượng](evaluation.md) để biết từng ca.

## Cài

```bash
cargo add vietpii            # Rust
pip install vietpii          # Python
npm install vietpii-wasm     # trình duyệt và Node
gem install vietpii          # Ruby
```

Go, Java và .NET: xem [README](https://github.com/hwanngo/vietpii#cài-đặt).

## Tài liệu

| | |
|---|---|
| [Kiến trúc](architecture.md) | Một văn bản đi qua những bước nào, và vì sao khử chồng lấn làm hai bước |
| [Binding: ngôn ngữ nào đi đường nào](bindings.md) | Vì sao Python dùng PyO3, còn Go và Java dùng chung một C ABI |
| [Đo chất lượng](evaluation.md) | Bảng điểm từng loại thực thể, và từng ca bỏ sót trên bộ viết tay |
| [Hiệu năng](performance.md) | Thông lượng, độ trễ, và cách đo để con số có nghĩa |
| [Fuzzing](fuzzing.md) | Những bất biến về span mà fuzzer canh |
| [Nguồn dựa trên mô hình](ner.md) | Vì sao mô hình NER **không** được đưa vào, và cách dùng LLM chạy tại chỗ thay thế |
| [Tình trạng xác minh](verification.md) | Từng bảng tra cứu và từng trích dẫn pháp lý: đã đối chiếu văn bản gốc hay chưa |

Tài liệu API theo từng hàm nằm ở [docs.rs/vietpii](https://docs.rs/vietpii).
Mã nguồn ở [github.com/hwanngo/vietpii](https://github.com/hwanngo/vietpii).

## In English

vietpii is an open-source library that detects and redacts Vietnamese personal
data (PII) in text — citizen ID numbers, tax codes, phone numbers, licence
plates, health insurance cards, bank accounts, coordinates, names and
addresses, 20 entity
types, using rules rather than a model. One Rust core serves Rust, a CLI,
Python, the browser via WebAssembly, Go, Ruby, Java and .NET, and works as a
Presidio recognizer. It scores F1 0.974 against 0.193 for default Presidio on
the same 5,000 synthetic samples, and micro F1 0.955 on a harder hand-written
set.
The documentation is written in Vietnamese; the API reference on
[docs.rs](https://docs.rs/vietpii) is in Vietnamese too.
