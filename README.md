# vietpii

Phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt. Lõi viết bằng
Rust, có binding Python, WebAssembly, Go, Ruby, Java và .NET, dùng được làm
recognizer cho Presidio.

```
                       ┌──────────────┐
  "SĐT 0912345678" ──► │ vietpii core │ ──► PHONE 0.99  →  "SĐT <PHONE_1>"
                       │    (Rust)    │
                       └──────┬───────┘
     ┌───────┬───────┬────────┼───────┬──────┬──────┬──────┬────────┐
    Rust    CLI    Python    WASM     Go    Ruby   Java   .NET   Presidio
                                      └────── C ABI ───────┘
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

Trên bộ test tổng hợp 5 000 mẫu, cả ba cấu hình chịu cùng điều kiện
([`bench/comparison.md`](bench/comparison.md)):

| | Precision | **Recall** | F1 |
|---|---:|---:|---:|
| Presidio mặc định | 0,130 | **0,369** | 0,193 |
| Presidio + regex Việt Nam | 0,148 | **0,512** | 0,230 |
| **vietpii** | **0,976** | **0,973** | **0,974** |

## Nhận ra những gì

| Thực thể | Cách nhận | Che mặc định |
|---|---|:--:|
| `NATIONAL_ID` | 12 số, kiểm cấu trúc: mã tỉnh, thế kỷ+giới tính, năm sinh | ✓ |
| `PERSONAL_TAX_ID` | từ 01/07/2025 trùng số định danh (TT 86/2024/TT-BTC) | ✓ |
| `COMPANY_TAX_ID` | 10 hoặc 13 số, cần từ khóa | — |
| `OLD_ID_CARD` | CMND 9 số, bắt buộc có từ khóa | ✓ |
| `PASSPORT` | 1–2 chữ cái + 7 số, bắt buộc có từ khóa | ✓ |
| `PHONE` | quy hoạch kho số, nhận cả `+84`/`0084`, chuẩn hóa về E.164 | ✓ |
| `EMAIL` | cú pháp, kể cả dạng viết tránh bot `ten (at) vi du (dot) com` | ✓ |
| `URL` | cú pháp | — |
| `IP_ADDRESS` | IPv4 và IPv6, phân biệt với số phiên bản | ✓ |
| `BANK_CARD` | 16–19 số, hoặc 15 số nếu là Amex và có nhãn thẻ; kiểm Luhn, biết BIN Napas 9704 | ✓ |
| `BANK_ACCOUNT` | 8–16 số, cần từ khóa, loại số tiền | ✓ |
| `SOCIAL_INSURANCE` | mã số BHXH 10 số, cần từ khóa | ✓ |
| `HEALTH_INSURANCE` | thẻ BHYT 15 ký tự: mã đối tượng + mức hưởng + mã tỉnh + mã BHXH; nhận cả khi in cách nhóm | ✓ |
| `LICENSE_PLATE` | TT 79/2024/TT-BCA, 20 ký hiệu seri + seri đặc biệt; nhận cả biển cũ 3 và 4 số còn lưu thông theo Điều 39 | ✓ |
| `DRIVER_LICENSE` | GPLX 12 số theo TT 35/2024/TT-BGTVT; **dài đúng bằng CCCD** nên bắt buộc có từ khóa | ✓ |
| `DATE_OF_BIRTH` | ngày sinh, 4 dạng viết; **bắt buộc có từ khóa** vì ngày tháng tự nó không phải PII | ✓ |
| `DEVICE_ID` | IMEI 15 số (kiểm Luhn); địa chỉ MAC, cả lối `aa:bb:…` lẫn lối Cisco `3c5a.b411.2233` | ✓ |
| `PERSON` | từ điển họ/đệm/tên + ngữ cảnh; mô hình là tùy chọn | ✓ |
| `ADDRESS` | tín hiệu cấu trúc + danh mục đơn vị hành chính trước và sau sắp xếp 2025 | ✓ |
| `GEO_LOCATION` | cặp vĩ độ/kinh độ; khung Việt Nam tự đủ, ngoài khung cần từ khóa | ✓ |

## Cài đặt

| Gói | Chợ | Cài |
|---|---|---|
| `vietpii` | [crates.io](https://crates.io/crates/vietpii) · [docs.rs](https://docs.rs/vietpii) | `cargo add vietpii` |
| `vietpii-cli` | [crates.io](https://crates.io/crates/vietpii-cli) | `cargo install vietpii-cli` |
| `vietpii-llm` | [crates.io](https://crates.io/crates/vietpii-llm) · [docs.rs](https://docs.rs/vietpii-llm) | `cargo add vietpii-llm` |
| `vietpii` (Python) | [PyPI](https://pypi.org/project/vietpii/) | `pip install vietpii` |
| `vietpii-llm` (Python) | [PyPI](https://pypi.org/project/vietpii-llm/) | `pip install vietpii-llm` |
| `vietpii-wasm` | [npm](https://www.npmjs.com/package/vietpii-wasm) | `npm install vietpii-wasm` |
| `vietpii` (gem) | [RubyGems](https://rubygems.org/gems/vietpii) | `gem install vietpii --pre` |
| Go | theo kho, thẻ `bindings/go/v0.1.0-rc.5` | `go get github.com/hwanngo/vietpii/bindings/go` |

Gem có bản dựng sẵn cho năm nền tảng (linux và macOS trên x86-64 lẫn arm64,
Windows x64); ngoài danh sách đó thì `gem install` lấy bản không nhúng thư viện
và bạn tự trỏ `VIETPII_LIBRARY`.

Go không đi qua chợ nào: `go get` đọc thẳng thẻ module của kho, nên nó chỉ thấy
bản nào có thẻ `bindings/go/v…`. rc.4 không có thẻ ấy, nên trong suốt vòng đời
rc.4 thì `go get` vẫn giải ra rc.3.

Java và .NET chưa lên chợ nào. Gói NuGet và jar đều đính sẵn ở
[Releases](https://github.com/hwanngo/vietpii/releases), nên không cần dựng lại
từ kho; nguồn nằm ở [`bindings/dotnet`](bindings/dotnet) và
[`bindings/java`](bindings/java).

### Trong lúc còn là bản thử

Phiên bản duy nhất đang công khai là prerelease (`0.1.0-rc.5`). Hầu hết công cụ
phục vụ prerelease khi chưa có bản ổn định nào, nên các lệnh trên chạy đúng như
đã ghi — **trừ `cargo install` và `gem install`**, vì cả hai loại prerelease ra
khỏi phép giải mặc định:

```bash
cargo install vietpii-cli --version 0.1.0-rc.5
```

```bash
gem install vietpii --pre
```

Trên npm thì `vietpii-wasm@next` trỏ bản mới nhất ngay khi đường ống chạy
xong, còn thẻ `latest` được **chuyển bằng tay** sau mỗi lần phát hành — nên ngay
sau một bản mới, `npm install vietpii-wasm` có thể còn lấy bản trước đó. Điều đó
không tự nhiên mà có: `latest` từng mắc ở `0.1.0-rc.2`, bản chưa chạy được trong
Node và chưa có kiểu TypeScript thật. Mục Trạng thái ở cuối trang nói vì sao.

Còn `Cargo.toml` thì đừng viết tay `vietpii = "0.1"`: dải đó không khớp một
prerelease nào. Dùng `cargo add vietpii` và để cargo tự điền.

Hai ngoại lệ ấy tự hết khi `0.1.0` ra mắt: prerelease thôi là lựa chọn duy nhất,
và lệnh trong bảng chạy nguyên văn.

## Dùng

### Rust

```bash
cargo add vietpii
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
cargo install vietpii-cli --version 0.1.0-rc.5   # xem mục Cài đặt

echo "SĐT 0912345678" | vietpii analyze
vietpii redact --operator pseudonymize --mapping map.json ho-so.txt
vietpii redact --jsonl --field message logs.jsonl > logs.redacted.jsonl
vietpii restore --mapping map.json tra-loi-cua-llm.txt
```

### Python

```bash
pip install vietpii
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
from presidio_analyzer.nlp_engine import NlpEngineProvider
from vietpii.presidio import build_analyzer

# Presidio luôn đòi một NlpEngine, kể cả khi vietpii không dùng tới nó. Không có
# model spaCy nào cho tiếng Việt, nên mượn model tiếng Anh: nó chỉ để Presidio
# khởi động được, mọi kết quả dưới đây đều do vietpii tìm ra.
nlp = NlpEngineProvider(nlp_configuration={
    "nlp_engine_name": "spacy",
    "models": [{"lang_code": "vi", "model_name": "en_core_web_lg"}],
}).create_engine()

analyzer = build_analyzer(language="vi", nlp_engine=nlp)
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

### Node / TypeScript

Cùng một gói npm, nhưng trong Node thì không cần `init`: `exports` có nhánh
`node` lo việc nạp wasm.

```ts
import { analyze, redact, restore, type Finding } from "vietpii-wasm";

const text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678";
const found: Finding[] = analyze(text);          // không phải `any`

for (const f of found) {
  console.log(f.entity, text.slice(f.charStart, f.charEnd));
}
```

Kiểu được `tsc --strict` kiểm thật, không chỉ khai cho có.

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
  <groupId>io.github.hwanngo</groupId>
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

### Ruby

```bash
cargo build --release -p vietpii-ffi
export VIETPII_LIBRARY="$PWD/target/release/libvietpii_ffi.dylib"
```

```ruby
text = "Anh Nguyễn Văn An, SĐT 0912345678"
engine = Vietpii::Engine.new

engine.analyze(text).each do |f|
  # Ruby và Rust đều đếm byte: byteslice cắt đúng chỗ.
  puts "#{f.entity} #{text.byteslice(f.start, f.finish - f.start)}"
end
```

[`bindings/ruby`](bindings/ruby) — gem Ruby thuần qua `ffi`, trên RubyGems.
Layout struct được kiểm ngay lúc `require`.

### .NET / C#

```bash
cargo build --release -p vietpii-ffi
export VIETPII_LIBRARY="$PWD/target/release/libvietpii_ffi.dylib"
```

```csharp
var text = "Anh Nguyễn Văn An, SĐT 0912345678";
using var engine = Engine.CreateDefault();

foreach (var f in engine.Analyze(text))
{
    // Start/End là đơn vị mã UTF-16: Substring cắt đúng chỗ.
    Console.WriteLine($"{f.Entity} {text.Substring(f.Start, f.End - f.Start)}");
}

using var r = engine.Redact(text);
Console.WriteLine(r.Text);       // Anh <PERSON_1>, SĐT <PHONE_1>
Console.WriteLine(r.Restore());  // Anh Nguyễn Văn An, SĐT 0912345678
```

[`bindings/dotnet`](bindings/dotnet) — .NET 8+, P/Invoke. Chưa lên NuGet; lấy
`.nupkg` ở [Releases](https://github.com/hwanngo/vietpii/releases), nó mang sẵn
thư viện native cho cả năm RID. Layout struct được kiểm trước lời gọi native
đầu tiên.

## Che như thế nào

| Operator | Kết quả | Khôi phục |
|---|---|---|
| `Label` | `<PHONE>` | chỉ khi mỗi loại xuất hiện một lần |
| `Remove` | *(xóa)* | không |
| `Mask { keep_last, ch }` | `******5678` | không |
| `Hash { key, len }` | `<PHONE:3f9a1c2b>` | không, nhưng ổn định giữa các văn bản |
| `Pseudonymize` | `<PHONE_1>` | **có** |

`Pseudonymize` là lựa chọn cho luồng dùng LLM: gửi văn bản đã che đi, nhận câu
trả lời về, gọi `restore_in` để trả giá trị thật vào. Bí danh cấp theo **giá
trị**, nên `0912345678` và `+84 912 345 678` dùng chung một nhãn.

## Chất lượng

Chỉ dùng luật, **không có mô hình nào**. Hai bộ đo, và con số đáng tin là **bộ
viết tay**:

| | dữ liệu sinh (46 562 nhãn) | **bộ viết tay** (553 nhãn) |
|---|---:|---:|
| micro F1 | 0,976 | **0,948** |
| micro precision | 0,977 | 0,961 |
| micro recall | 0,974 | **0,935** |
| `PERSON` F1 | 0,957 | **0,948** |
| `ADDRESS` F1 | 0,929 | **0,944** |
| thực thể có cấu trúc | 1,000 | **0,769–1,000** |

`PERSON` và `ADDRESS` vượt mục tiêu thiết kế 0,80 trên **cả hai** bộ, chưa
cần mô hình nào.

**Dữ liệu sinh nói tốt hơn thực tế** và đây là chỗ dễ bị trích dẫn sai: bộ sinh
bốc tên, địa danh và định dạng từ chính những từ điển mà bộ nhận dùng, nên nó
không thấy được thứ nó không biết. Khoảng cách nằm gần hết ở **recall**.

Đáng chú ý hơn cả: **thực thể có cấu trúc cũng tụt, và tụt mạnh hơn `PERSON`.**
Trên dữ liệu sinh chúng đạt 1,000 vì bộ sinh viết chúng đúng khuôn; trên bộ viết
tay thì `SOCIAL_INSURANCE` recall **0,769** và `DRIVER_LICENSE` **0,857**, vì văn
bản thật viết chúng theo những cách mẫu không bắt. Precision của chúng vẫn
**1,000**, nên **chúng bỏ sót chứ không báo bừa**. Đừng trích con số 0,999–1,000
mà không nói nó là trên dữ liệu sinh.

**Các bản vá tháng 12/2026 không làm cột trái nhúc nhích một chữ số nào.** Nhận
IPv6, cứu PII khỏi bị chú thích URL nuốt, bỏ quyền phủ quyết của đối thủ không
khớp độ dài, sửa nhãn vàng MST 13 số, đọc tiêu đề cột của bảng — bộ viết tay đi
từ 0,901 lên 0,916 còn dữ liệu sinh đứng nguyên 0,976. Bộ sinh không thấy được
những lỗi ấy vì nó dùng chung giả định với bộ nhận: nó không viết PII vào query string, không viết IPv6,
không đặt số cố định cạnh chữ "chi nhánh".

**Bản vá ranh giới span địa chỉ là ngoại lệ duy nhất: nó nhúc nhích cả hai cột.**
Nới span sang trái lấy mọi token viết hoa, mà tên người viết hoa y như tên khu
phố; nới sang phải thì không chặn dãy số dài nào. Nên dòng biểu mẫu
"Nguyễn Hoàng Nghĩa, 25/7 Tân Thịnh, P.12, Q.Bình Thạnh, TP.HCM, 0987654321,
8123456789" ra **đúng một** `ADDRESS` trải từ chữ đầu đến chữ cuối. Hại không
nằm ở span xấu mà ở chỗ ba nhãn biến mất cùng lúc — `PERSON`, `PHONE`,
`PERSONAL_TAX_ID` — và cái nuốt chúng thì mang nhãn sai. Vá xong: `ADDRESS` F1
0,921 → **0,944**, `PHONE` 0,945 → 0,951, `PERSON` 0,939 → 0,942, micro 0,916 →
0,920; trên dữ liệu sinh `PHONE` được thêm 5 nhãn và không thực thể nào tụt. Đây
là lỗi **ranh giới**, không phải lỗi từ vựng, nên cả hai bộ đo đều thấy.

**Một phần mức tăng là của bộ đo, không phải của bộ nhận, và hai thứ ấy phải
tách bạch.** Bộ đo cắt mỗi dòng một mẫu, nên một cái bảng bị xé thành những hàng
rời và không hàng nào còn dòng tiêu đề. Hàng
`| 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |` đứng một mình **không chứa** dấu
hiệu nào nói cột thứ tư là BHXH, nên nhãn vàng ở đó đòi thứ mà chính mẫu không
mang — không bộ nhận nào đạt được, dù đúng đến đâu. Hai thay đổi đều cần, và
không cái nào tự nó làm được gì: bộ nhận học đọc tiêu đề cột, còn bộ đo học gộp
một bảng thành một mẫu (`<<<` / `>>>`). **Số nhãn không đổi — vẫn 553** — nên đây
là trả lại ngữ cảnh vốn có sẵn trong file, không phải gán lại nhãn cho dễ.

**Và chính cái tiêu đề cột ấy có một recognizer không đọc.** `date_of_birth` là
recognizer số duy nhất gọi thẳng vào lớp ngữ cảnh thay vì đi qua helper có tra
bảng — vì span của nó dài hơn dãy số và cửa sổ của nó bị bó vào trong dòng. Hậu
quả: trong `| STT | Nhân viên | Ngày sinh | BHXH | GPLX |`, hai cột `BHXH` và
`GPLX` nhận đúng còn cột ngày sinh bỏ sót **cả bốn hàng**, ngay dưới một tiêu đề
viết rõ "Ngày sinh". Cùng với một từ khóa thiếu (`sổ tiết kiệm` cũng mang một số
tài khoản) và một biểu mẫu xuống dòng mà bộ đo còn xé rời: `DATE_OF_BIRTH` F1
0,840 → **0,945**, `BANK_ACCOUNT` 0,811 → **0,872**, `NATIONAL_ID` 0,889 →
**0,904**, micro 0,920 → **0,928**. Không thực thể nào tụt, dữ liệu sinh đứng
nguyên không nhúc nhích (cả hai thực thể ấy đã 1,000 ở đó từ đầu — đúng cái điểm
mù mà bộ sinh có).

**Hai lỗ hổng định dạng, tìm ra khi đi soi hai số recall thấp nhất.** `(028) 3812
4477` là cách viết số cố định phổ biến nhất ở Việt Nam, mà `)` không phải dấu
ngăn nên dãy đứt làm đôi và nhãn biến mất. Và thẻ American Express dài **15** số,
trong khi cổng độ dài của `BANK_CARD` là 16–19 — tệ hơn: một dãy 15 số qua được
Luhn thì `is_imei` nhặt lấy, nên cùng một dãy vừa là một bỏ sót `BANK_CARD` vừa
là một báo thừa `DEVICE_ID`. Vá xong: `PHONE` F1 0,951 → **0,964**, `BANK_CARD`
0,900 → **0,952** (recall 1,000), `DEVICE_ID` precision 0,923 → **1,000**, micro
0,928 → **0,932**. File mẫu âm vẫn 1,000.

Hai số recall thấp nhất thì **không** vá được bằng luật, và đó mới là kết luận
của lượt soi ấy: `PERSONAL_TAX_ID` và `OLD_ID_CARD` đều 0,625, nhưng năm trong
sáu ca bỏ sót không có từ khóa nào trong mẫu, còn ca thứ sáu vướng một câu hỏi
chính sách — MST 10 số của doanh nghiệp và của cá nhân giống hệt nhau, nên lật
mặc định sang "cá nhân" là đổi hành vi che dữ liệu, không phải sửa một lỗi. Xem
mục 31 của [`docs/verification.md`](docs/verification.md).

Một nửa kết luận ấy sau này **sai**: `OLD_ID_CARD` lên 1,000 nhờ dấu hiệu đồng
hiện diện (mục 46), thứ thay từ khóa bằng cái tên đứng cùng dòng. Nửa còn lại —
`PERSONAL_TAX_ID` — vẫn đứng nguyên, và vẫn vì đúng lý do ấy: mười chữ số trần
trụi là hình dạng mà ba nhãn cùng nhận, nên bằng chứng "có người bên cạnh" không
đủ để chọn nhãn nào.

**Hai thực thể đầu tiên đạt 1,000 cả precision lẫn recall trên bộ viết tay**, và
cả hai về đó bằng cùng một kiểu vá: đọc được cách viết mà con người vẫn đọc
được. Thẻ BHYT in trên tấm thẻ thật thì **tách nhóm** — `HC4 79 0123456789` —
nhưng cổng cũ đòi một token dài đúng 15 ký tự, nên nó bỏ qua cách in của chính
cái thẻ nó đi nhận. Còn `thuyen.dao (at) example (dot) net` tồn tại để người đọc
được mà máy quét thì không; `emails` neo vào ký tự `@`, đúng thứ cách viết ấy cố
ý bỏ đi. Vá xong: `EMAIL` F1 0,984 → **1,000**, `HEALTH_INSURANCE` 0,947 →
**1,000**, micro 0,932 → **0,934**. `normalized` mang địa chỉ đã gỡ ngụy trang và
mã thẻ đã gộp, nên bản ghi vẫn dùng được sau khi che.

**Và một lần nữa, kết quả chính của lượt soi cuối là thứ *không* vá.** Nối hai
cột khi xuất file làm `079123456789` + `0912345678` dính thành một dãy 22 số mà
không recognizer nào nhận — mất trắng hai nhãn, không phải sai biên. Dấu phân
cách, thứ duy nhất chứng minh được ranh giới, chính là thứ bị xóa; nên bằng chứng
phải đến từ chỗ khác: **cả hai nửa cùng qua phép kiểm cấu trúc của riêng nó, và
chỉ tách được đúng một cách**. Đo trên 200 000 dãy ngẫu nhiên mỗi độ dài: tỉ lệ
một dãy tách được là 0,36 % ở 20 số, 0,03 % ở 24 số. Nhưng ba ca dán liền còn
lại thì **bị từ chối**, mỗi ca một lý do đã kiểm: một ca hóa ra không phải lỗi
dán liền (dấu gạch ngang vẫn tách đúng; hai nhãn sót vì lý do khác), một ca có
nửa hộ chiếu không có checksum nào để tự kiểm, và hai ca tên-dính-địa-chỉ thì
ranh giới "chữ gặp số" trùng đúng hình dạng của biển số, mã đơn và số căn hộ.
`NATIONAL_ID` F1 0,904 → **0,919**, `PHONE` 0,964 → **0,970**, micro 0,934 →
**0,936** — hai nhãn, và `01-hard-negatives` vẫn 1,000.

File mẫu âm 96 dòng đạt precision 1,000: **không báo thừa**.

Bộ sinh cố ý tạo **12,5 % tên nằm ngoài từ điển** và lấy phân bố độ dài tên từ
số liệu thật — xem [`docs/evaluation.md`](docs/evaluation.md).

Ba lớp canh bất biến về span: unit test, property test và fuzz — lần chạy gần
nhất 2,38 triệu lượt không có panic nào ([`docs/fuzzing.md`](docs/fuzzing.md)).

Thông lượng: **≈ 50 MB/s** một nhân trên văn xuôi mật độ PII thực tế, 15,6 MB/s
trên văn bản dày đặc PII. Mục tiêu thiết kế là 50 MB/s, và số đo nằm **sát vạch**
(49,92–50,03 qua hai lần chạy), nên đừng coi là đã vượt — xem
[`docs/performance.md`](docs/performance.md).

Bộ nhớ: đỉnh khoảng **40 lần kích thước đầu vào** trên văn bản dày PII, tuyến
tính theo độ dài. Tài liệu vài trăm KB thì không ai để ý; **một tài liệu 100 MB
trong một lần gọi sẽ ngốn cỡ 4 GB**, nên hãy cắt nhỏ hoặc dùng `analyze_batch`.

[`docs/performance.md`](docs/performance.md) nói rõ thời gian và bộ nhớ đi đâu,
cần gì để đạt mục tiêu, và một chi phí bậc hai mà bộ đo chất lượng không bắt
được.

## Thiết kế

Sáu bước; bước 4 là tùy chọn và bước 1–3, 5–6 chạy được không cần mô hình nào —
đó là lý do thư viện chạy được trong WASM:

1. **Chuẩn hóa** — NFC, bỏ dấu, chữ thường, **giữ bảng ánh xạ byte→byte** nên
   kết quả luôn trỏ về văn bản gốc dù tìm trên bản đã bỏ dấu.
2. **Quét một lượt** — Aho–Corasick cho từ khóa ngữ cảnh, cùng lúc tách dãy chữ
   số và token.
3. **Recognizer theo luật** — số, mẫu, tên người, địa chỉ.
4. **Nguồn mô hình** *(tùy chọn)* — trait công khai `NerEngine`: ONNX sau feature
   `ner`, hoặc LLM qua crate `vietpii-llm`, hoặc bản cài của bạn. Nó **chỉ thêm**
   kết quả, không bao giờ xóa kết quả của luật.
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
crates/vietpii-ffi    C ABI dùng chung cho Go, Java, Ruby và .NET (chỗ duy nhất có unsafe)
crates/vietpii-llm    nguồn phụ trợ gọi LLM trên máy hoặc mạng nội bộ
crates/vietpii-llm-py gói Python riêng cho nguồn LLM
bindings/go         module Go (cgo)
bindings/java       artifact Maven (Panama)
bindings/ruby       gem Ruby thuần (ffi)
bindings/dotnet     gói NuGet (P/Invoke)
python/ner-train    script fine-tune + xuất ONNX
smoke/              kiểm gói đã phát hành từ crates.io/PyPI/npm/go get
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
  fine-tune đã có ([`docs/ner.md`](docs/ner.md)), mô hình thì chưa. Đường LLM
  thì đã chạy thật ([`crates/vietpii-llm`](crates/vietpii-llm/README.md)).
- Recall trên bộ viết tay còn **0,935**, chủ yếu ở các thực thể có cấu trúc viết
  theo dạng mẫu không bắt ([`docs/evaluation.md`](docs/evaluation.md)).
- Một số bảng tra cứu chưa đối chiếu văn bản gốc
  ([`docs/verification.md`](docs/verification.md)).
- Đã phát hành `0.1.0-rc.5` lên crates.io (`vietpii`, `vietpii-cli`,
  `vietpii-llm`), PyPI (`vietpii`, `vietpii-llm`) và RubyGems (`vietpii`, năm bản
  platform cộng một bản chung). **Chưa** lên Maven Central và NuGet; cả hai gói ấy
  đính kèm ở Releases. NuGet còn chờ một secret `NUGET_USER` cùng một publishing
  policy cho phép đẩy gói **mới**.
- Trên npm, đường ống chạy `npm stage publish`, nên mỗi bản dừng ở trạng thái
  **staged** và chỉ lên chợ sau khi được duyệt bằng 2FA trong giao diện npm — một
  bước mà CI không làm thay được. `next` nhận bản mới ngay khi duyệt xong, còn
  `latest` vẫn phải chuyển bằng tay sau đó, nên ngay sau một bản mới
  `npm install vietpii-wasm` chưa chắc lấy bản mới nhất. Trước rc.4 thì `latest`
  mắc tận `0.1.0-rc.2` — bản không chạy được trong Node và không có README — vì
  rc.2 chiếm thẻ ấy từ trước khi đường ống biết rằng một prerelease không nên
  chiếm `latest`. Job npm gắn `next` đúng như thiết kế; việc chuyển `latest` để
  tay là có chủ ý. Lý do: npm bắt `latest` phải trỏ đi đâu đó, mà mọi bản đã phát
  hành đều là prerelease — nên câu hỏi không phải "prerelease hay không" mà là
  "prerelease nào", và để nó mắc ở bản cũ nhất, hỏng nhất là lựa chọn tệ nhất
  trong các lựa chọn. Khi `0.1.0` ổn định lên chợ thì job sẽ tự gắn `latest` và
  chỗ này hết là ngoại lệ.
- Thông lượng **sát vạch** mục tiêu chứ chưa vượt: ba lần chạy cho 49,92–50,13
  MB/s quanh đích 50, tức bộ đo không phân biệt được "vừa đạt" với "vừa hụt".
- Đỉnh bộ nhớ **41,3×** đầu vào. Hướng hạ tiếp theo — nén bảng ánh xạ
  byte-sang-byte của `Normalized` — **chưa đo**, và nó đổi `to_original` từ O(1)
  sang O(log n) ([`docs/performance.md`](docs/performance.md)).
- `decode_percent_encoding` chỉ có ở lõi Rust và CLI, **chưa lộ ra binding nào**.

## Giấy phép

MIT **hoặc** Apache-2.0, tùy bạn chọn.

Một phần từ điển tên lấy từ [duyet/vietnamese-namedb](https://github.com/duyet/vietnamese-namedb)
(MIT, Copyright (c) 2016 Van-Duyet Le). Permission notice của nguồn đó nằm trong
header của `crates/vietpii/data/given_names.txt`, tức ngay trong chính file dữ
liệu, nên nó đi theo mọi bản phát hành.
