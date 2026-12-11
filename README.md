# vietpii

Phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt. Lõi viết bằng
Rust, có binding Python, WebAssembly, Go và Java, dùng được làm recognizer cho
Presidio.

```
                       ┌──────────────┐
  "SĐT 0912345678" ──► │  vietpii core  │ ──► PHONE 0.99  →  "SĐT <PHONE_1>"
                       │   (Rust)     │
                       └──────┬───────┘
      ┌───────┬───────┬────────┼────────┬───────┬───────┐
    Rust    CLI   Python    WASM    Go    Java  Presidio
                          (trình   └── C ABI ──┘
                          duyệt)
```

Mỗi ngôn ngữ đi một đường, và lựa chọn ấy có lý do: xem
[`docs/bindings.md`](docs/bindings.md).

> **Công cụ kỹ thuật, không phải tư vấn pháp lý.** Dùng vietpii không tự làm hệ
> thống của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15 hay Nghị định
> 356/2025/NĐ-CP. Thư viện giúp bạn tìm và che dữ liệu; phần còn lại là việc của
> bạn và luật sư của bạn.

## Vì sao

Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15 có hiệu lực **01/01/2026**. Presidio —
thư viện PII được dùng rộng rãi nhất — không có bộ nhận diện nào cho tiếng Việt:
không hiểu số định danh cá nhân, mã số thuế, biển số xe, và nhận tên người Việt
rất kém.

Trên bộ test tổng hợp 400 mẫu ([`bench/comparison.md`](bench/comparison.md)):

| | Precision | **Recall** | F1 |
|---|---:|---:|---:|
| Presidio mặc định | 0,136 | **0,367** | 0,198 |
| Presidio + regex Việt Nam | 0,160 | **0,526** | 0,245 |
| **vietpii** | **0,971** | **0,969** | **0,970** |

## Nhận ra những gì

| Thực thể | Cách nhận | Che mặc định |
|---|---|:--:|
| `NATIONAL_ID` | 12 số, kiểm cấu trúc: mã tỉnh, thế kỷ+giới tính, năm sinh | ✓ |
| `PERSONAL_TAX_ID` | từ 01/07/2025 trùng số định danh (TT 86/2024/TT-BTC) | ✓ |
| `COMPANY_TAX_ID` | 10 hoặc 13 số, cần từ khóa | — |
| `OLD_ID_CARD` | CMND 9 số, bắt buộc có từ khóa | ✓ |
| `PASSPORT` | 1–2 chữ cái + 7 số, bắt buộc có từ khóa | ✓ |
| `PHONE` | quy hoạch kho số, nhận cả `+84`/`0084`, chuẩn hóa về E.164 | ✓ |
| `EMAIL` | cú pháp | ✓ |
| `URL` | cú pháp | — |
| `IP_ADDRESS` | IPv4, phân biệt với số phiên bản | ✓ |
| `BANK_CARD` | 16–19 số, kiểm Luhn, biết BIN Napas 9704 | ✓ |
| `BANK_ACCOUNT` | 8–16 số, cần từ khóa, loại số tiền | ✓ |
| `SOCIAL_INSURANCE` | mã số BHXH 10 số, cần từ khóa | ✓ |
| `HEALTH_INSURANCE` | thẻ BHYT 15 ký tự: mã đối tượng + mức hưởng + mã tỉnh + mã BHXH | ✓ |
| `LICENSE_PLATE` | TT 79/2024/TT-BCA, 20 ký hiệu seri + seri đặc biệt; nhận cả biển cũ 3 và 4 số còn lưu thông theo Điều 39 | ✓ |
| `DRIVER_LICENSE` | GPLX 12 số theo TT 35/2024/TT-BGTVT; **dài đúng bằng CCCD** nên bắt buộc có từ khóa | ✓ |
| `DATE_OF_BIRTH` | ngày sinh, 4 dạng viết; **bắt buộc có từ khóa** vì ngày tháng tự nó không phải PII | ✓ |
| `DEVICE_ID` | IMEI 15 số (kiểm Luhn) và địa chỉ MAC | ✓ |
| `PERSON` | từ điển họ/đệm/tên + ngữ cảnh; NER là tùy chọn | ✓ |
| `ADDRESS` | tín hiệu cấu trúc + danh mục đơn vị hành chính trước và sau sắp xếp 2025 | ✓ |

## Dùng

### Rust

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

// Bí danh nhất quán: cùng một người luôn cùng một nhãn, và khôi phục được.
let out = engine.redact("Gọi 0912345678 cho anh An", &Operator::default());
assert_eq!(out.text, "Gọi <PHONE_1> cho anh An");
assert_eq!(out.restore(), "Gọi 0912345678 cho anh An");
```

### CLI

```bash
cargo install vietpii-cli

echo "SĐT 0912345678" | vietpii analyze
vietpii redact --operator pseudonymize --mapping map.json ho-so.txt
vietpii redact --jsonl --field message logs.jsonl > logs.redacted.jsonl
vietpii restore --mapping map.json tra-loi-cua-llm.txt
```

### Python

```bash
pip install vietpii          # tên `vietpii` trên PyPI đã có người khác dùng
```

```python
import vietpii

for f in vietpii.analyze("Anh Nguyễn Văn An, SĐT 0912345678"):
    print(f.entity, f.text)          # offset ký tự: f.char_start / f.char_end

r = vietpii.redact("SĐT 0912345678")
r.text                                # 'SĐT <PHONE_1>'
r.restore_in(llm_answer)              # trả giá trị thật vào câu trả lời của LLM
```

### Presidio

```python
from presidio_analyzer import AnalyzerEngine
from vietpii.presidio import VietPiiRecognizer

analyzer = AnalyzerEngine()
analyzer.registry.add_recognizer(VietPiiRecognizer())
analyzer.analyze(text="SĐT 0912345678", language="vi")
```

### Trình duyệt (WebAssembly)

```js
import init, { Engine } from "vietpii-wasm";
await init();

const engine = new Engine({ threshold: 0.4 });
engine.analyze("SĐT 0912345678");   // charStart/charEnd là offset UTF-16 của JS
```

Văn bản không rời khỏi máy người dùng. Demo: [`web/demo`](web/demo).

### Go

```bash
cd bindings/go && ./build.sh      # cgo cần thư viện native dựng trước
```

```go
engine, _ := vietpii.New()
defer engine.Close()

for _, f := range found {
    // Go và Rust đều đếm byte, nên offset dùng trực tiếp được.
    fmt.Println(f.Entity, text[f.Start:f.End])
}
```

[`bindings/go`](bindings/go) — cần Rust toolchain để dựng thư viện tĩnh.

### Java

```xml
<dependency>
  <groupId>io.github.hwan</groupId>
  <artifactId>vietpii</artifactId>
  <version>0.1.0</version>
</dependency>
```

```java
try (Engine engine = Engine.create()) {
    for (Finding f : engine.analyze("Anh Nguyễn Văn An, SĐT 0912345678")) {
        // start/end là đơn vị mã UTF-16: substring cắt đúng chỗ.
        System.out.println(f.entity() + " " + text.substring(f.start(), f.end()));
    }
}
```

[`bindings/java`](bindings/java) — JDK 22+ (Panama, không JNI). Thư viện native
cho năm nền tảng phổ biến nhúng sẵn trong jar.

## Che như thế nào

| Operator | Kết quả | Khôi phục |
|---|---|---|
| `Label` | `<PHONE>` | chỉ khi mỗi loại xuất hiện một lần |
| `Remove` | *(xóa)* | không |
| `Mask { keep_last }` | `******5678` | không |
| `Hash { key }` | `<PHONE:3f9a1c2b>` | không, nhưng ổn định giữa các văn bản |
| `Pseudonymize` | `<PHONE_1>` | **có** |

`Pseudonymize` là lựa chọn cho luồng dùng LLM: gửi văn bản đã che đi, nhận câu
trả lời về, gọi `restore_in` để trả giá trị thật vào. Bí danh cấp theo **giá
trị**, nên `0912345678` và `+84 912 345 678` dùng chung một nhãn.

## Chất lượng

20 000 mẫu tổng hợp, chỉ dùng luật, **không có mô hình**:

micro P **0,973** · R **0,972** · F1 **0,973** — [`docs/evaluation.md`](docs/evaluation.md)

Thực thể có cấu trúc đạt 0,999–1,000. `PERSON` 0,950 và `ADDRESS` 0,932, đều
vượt mục tiêu 0,80 của kế hoạch mà chưa cần NER.

Bộ sinh cố ý tạo **12,5 % tên nằm ngoài từ điển** và lấy phân bố độ dài tên từ
số liệu thật, nên con số này không còn là tự chấm điểm bằng chính từ điển của
mình — xem [`docs/evaluation.md`](docs/evaluation.md).

Ba lớp canh bất biến về span: unit test, property test và fuzz — lần chạy gần
nhất 5,37 triệu lượt không có panic nào ([`docs/fuzzing.md`](docs/fuzzing.md)).

**Điểm trên dữ liệu thật sẽ thấp hơn.** Dữ liệu tổng hợp dễ hơn, vì nó chỉ chứa
những biến thể mà người viết bộ sinh nghĩ ra được.

Thông lượng: **35 MB/s** một nhân trên văn xuôi mật độ PII thực tế. Mục tiêu của
kế hoạch là 50 MB/s — **chưa đạt**; [`docs/performance.md`](docs/performance.md)
nói rõ thời gian đi đâu và cần gì để đạt.

## Thiết kế

Sáu bước; bước 4 là tùy chọn và bước 1–3, 5–6 chạy được không cần mô hình nào —
đó là lý do thư viện chạy được trong WASM:

1. **Chuẩn hóa** — NFC, bỏ dấu, chữ thường, **giữ bảng ánh xạ byte→byte** nên
   kết quả luôn trỏ về văn bản gốc dù tìm trên bản đã bỏ dấu.
2. **Quét một lượt** — Aho–Corasick cho từ khóa ngữ cảnh, cùng lúc tách dãy chữ
   số và token.
3. **Recognizer theo luật** — số, mẫu, tên người, địa chỉ.
4. **NER** *(tùy chọn)* — ONNX sau feature `ner`.
5. **Giải quyết chồng lấn** — bao trùm thì giữ span rộng hơn; chồng lấn một phần
   thì giữ điểm cao hơn.
6. **Operator** — che theo cách đã chọn.

Hai nguyên tắc chi phối mọi quyết định:

**Bỏ sót nguy hiểm hơn che nhầm.** Khi phải chọn, engine chọn recall. Vì vậy khi
một `PERSON` nằm trong một `ADDRESS`, span rộng hơn thắng — giữ cái điểm cao hơn
sẽ làm lộ phần còn lại của địa chỉ.

**Bảng tra cứu sai chỉ làm giảm precision.** Không recognizer nào *loại* một ứng
viên vì mã của nó vắng mặt trong bảng; bảng chỉ *cộng* điểm. Một mã tỉnh mới ban
hành vẫn được báo, chỉ với điểm thấp hơn. Xem
[`docs/verification.md`](docs/verification.md) để biết bảng nào đã đối chiếu
bản gốc — một số thì **chưa**.

## Kho

```
crates/vietpii        lõi: không unsafe, không phụ thuộc bắt buộc nào nặng
crates/vietpii-cli    CLI `vietpii`
crates/vietpii-gen    bộ sinh dữ liệu tổng hợp (train/test)
crates/vietpii-eval   bộ đo P/R/F1 + cổng chặn hồi quy recall
crates/vietpii-py     binding Python (PyO3) + recognizer Presidio + LangChain
crates/vietpii-wasm   binding WebAssembly
crates/vietpii-ffi    C ABI dùng chung cho Go và Java (chỗ duy nhất có unsafe)
bindings/go         module Go (cgo)
bindings/java       artifact Maven (Panama)
python/ner-train    script fine-tune + xuất ONNX
bench/              script so sánh với Presidio
web/demo            demo chạy trong trình duyệt
```

## Dữ liệu

Toàn bộ dữ liệu huấn luyện và kiểm thử là **tổng hợp**. Không dùng dữ liệu cá
nhân thật, **kể cả dữ liệu đang công khai trên mạng**. Số thẻ trong test là số
thử nghiệm do chính tổ chức thẻ công bố.

## Trạng thái

0.1 đang làm. Chế độ chỉ-luật đã xong và có bộ đo. Chưa làm:

- **Chưa có mô hình NER nào được huấn luyện.** Đường suy luận ONNX và script
  fine-tune đã có ([`docs/ner.md`](docs/ner.md)), mô hình thì chưa.
- Một số bảng tra cứu chưa đối chiếu văn bản gốc
  ([`docs/verification.md`](docs/verification.md)).
- Chưa phát hành lên crates.io / PyPI / npm.
- Thông lượng còn thiếu 1,4 lần so với mục tiêu.

## Ghi công

Một phần từ điển tên lấy từ [duyet/vietnamese-namedb](https://github.com/duyet/vietnamese-namedb)
(MIT, Copyright (c) 2016 Van-Duyet Le).

## Giấy phép

MIT **hoặc** Apache-2.0, tùy bạn chọn.
