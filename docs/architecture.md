# Kiến trúc

## Pipeline

```
văn bản gốc
    │
    ├─1─► chuẩn hóa ──────────► "nguyen van an"  + bảng ánh xạ byte→byte
    │                            (NFC, bỏ dấu, chữ thường)
    │                            tùy chọn: giải %XX (decode_percent_encoding)
    │
    ├─2─► quét một lượt ──────► hit từ khóa (Aho–Corasick)
    │                            dãy chữ số
    │                            token chữ/số
    │
    ├─3─► recognizer theo luật ► numeric · pattern · person · address
    │
    ├─4─► nguồn mô hình ───────► span từ ONNX, hoặc từ LLM, hoặc từ bản cài
    │     (tùy chọn)             `NerEngine` của bạn — CHỈ THÊM, không xóa
    │
    ├─5─► đồng hiện diện ─────► ứng viên dưới ngưỡng + người cùng dòng → +0,18
    │
    ├─6─► giải quyết chồng lấn ► bao trùm → span rộng hơn
    │                            chồng một phần → điểm cao hơn
    │
    └─7─► operator ───────────► văn bản đã che + bảng ánh xạ khôi phục
```

Bước 1–3 và 5–7 không cần mô hình nào. Đó là lý do thư viện chạy được trong
WebAssembly và khởi động trong 0,3 µs.

Bước 4 là một trait công khai, `vietpii::NerEngine`, nối vào bằng
`EngineBuilder::ner(...)`. Lõi có một bản cài sau feature `ner` (ONNX), và crate
riêng `vietpii-llm` có một bản gọi LLM. Tự cài trait cũng được. Xem
[`ner.md`](ner.md).

## Chuẩn hóa giữ ánh xạ vị trí

Văn bản thật trộn NFC và NFD, trộn kiểu gõ dấu, và hay mất dấu hoàn toàn
("Nguyễn" → "Nguyen"). Để tìm được trong mọi biến thể, recognizer tìm trên bản
**đã bỏ dấu**; nhưng kết quả phải trỏ về đúng byte trong văn bản **gốc**.

`Normalized` giữ hai mảng song song: với mỗi byte của chuỗi đã chuẩn hóa, byte
đầu và byte cuối của ký tự gốc sinh ra nó. Nhờ đó `to_original()` luôn trả về
span nằm trên biên ký tự UTF-8 — bất biến này được property test và fuzz canh.

### Giải mã phần trăm, tùy chọn

`Engine::builder().decode_percent_encoding(true)` cho tầng chuẩn hóa giải cả
`%20` và `%E1%BA%A7` trước khi quét, để `Tran%20Thi%20Mai` tìm ra được. **Mặc
định tắt**, vì một dấu `%` trong văn bản thường không phải escape.

Hai chi tiết quan trọng:

- Span của kết quả vẫn trỏ vào văn bản **gốc**, tức bản còn mã hóa. Che một kết
  quả sẽ thay cả chuỗi `%E1%BA%A7`, không để lại byte lẻ.
- Cả dãy escape liền nhau được gom rồi giải một lần, vì một ký tự tiếng Việt mã
  hóa thành nhiều escape (`ầ` là `%E1%BA%A7`). Giải từng cái sẽ ra byte không
  thành UTF-8 hợp lệ; gặp dãy không giải được thì **để nguyên**, không đoán.

Mỗi ký tự gốc sinh ra **tối đa một** ký tự chuẩn hóa. Nhờ vậy token hóa làm trên
chuỗi đã chuẩn hóa rồi ánh xạ ngược, và `Word::folded` chỉ là một slice chứ
không phải chuỗi mới.

## Cho điểm

Mỗi recognizer trả về điểm trong `[0, 1]`, hợp thành từ:

**Điểm nền theo cấu trúc.** Số điện thoại có đầu số trong quy hoạch kho số được
0,75; đầu số lạ được 0,55.

**Tính hợp lệ cấu trúc là cổng, không phải điểm cộng.** Số định danh đúng cấu
trúc bắt đầu ở 0,55, sai cấu trúc ở 0,25 — dưới ngưỡng mặc định 0,40. Nếu chỉ
cộng điểm thì một dãy 12 số bất kỳ vẫn vượt ngưỡng.

**Từ khóa ngữ cảnh có suy giảm theo khoảng cách**, và **nhãn đứng sau giá trị thì
yếu hơn** (hệ số 0,6): tiếng Việt đặt nhãn trước giá trị ("CCCD: 001…"), nên một
từ khóa ở phía sau thường thuộc về câu khác.

**Đối thủ trừ điểm nhau.** Mã số thuế doanh nghiệp 10 số trông y hệt số di động.
Chỉ nhãn ở gần mới phân biệt được, nên `PHONE` bị trừ điểm khi một nhãn đối thủ
(`COMPANY_TAX_ID`, `BANK_ACCOUNT`…) ở gần hơn bất kỳ nhãn điện thoại nào.

**Đồng hiện diện là bằng chứng hạng hai.** Vài thực thể không có cấu trúc nào tự
kiểm được, nên recognizer bắt buộc phải thấy từ khóa mới báo — và cổng ấy đánh
rơi trọn những bản ghi viết theo lối liệt kê, nơi không có nhãn nào cả. Vắng từ
khóa, recognizer vẫn phát ra một **ứng viên dưới ngưỡng** (0,25), rồi một lượt
hậu kỳ trong `cooccurrence.rs` cộng 0,18 nếu **cùng dòng** có một `PERSON`,
`PHONE` hay `EMAIL` đã tự qua vạch. Kết quả 0,43 — qua ngưỡng, nhưng thấp hơn
hẳn cùng dãy số khi có từ khóa, vì bằng chứng gián tiếp thì điểm phải nói rõ là
gián tiếp.

Lượt này **chỉ chạm hai thực thể**: `PASSPORT` và `OLD_ID_CARD`. Đồng hiện diện
chỉ nói "dãy này là về một người", không nói nó là loại giấy tờ nào, nên với
những hình dạng mà nhiều nhãn cùng nhận — mười chữ số trần trụi, mười hai chữ số
— nâng điểm chỉ đổi một bỏ sót lấy một nhãn sai. Ba lần nới rộng đều bị số đo
bác; xem mục 46 của [`verification.md`](verification.md).

## Giải quyết chồng lấn

Hai bước, đều `O(n log n)`:

1. **Bao trùm thì giữ cái rộng hơn**, bất kể điểm. Một `PERSON` ("Nguyễn Huệ")
   nằm trong một `ADDRESS` ("25 Nguyễn Huệ, Quận 1") mà thắng theo điểm thì phần
   còn lại của địa chỉ sẽ bị lộ.
2. **Chồng lấn một phần thì giữ điểm cao hơn**, rồi tới span dài hơn.

Một chi tiết tinh tế trong `Engine::analyze`: lọc theo **ngưỡng** trước, nhưng
**chưa** lọc theo entity đang bật. Một thực thể không bật vẫn là bằng chứng —
"MST 0342027564" trông hệt một số di động, và chỉ khi để `COMPANY_TAX_ID` cùng
tham gia giải quyết chồng lấn thì nhãn `PHONE` mới bị loại, dù `COMPANY_TAX_ID`
không được báo ra.

## Phân biệt bằng dấu

Bỏ dấu để tìm được văn bản không dấu, nhưng bỏ dấu cũng gây nhầm: "Ngô" (họ) và
"ngõ" (đường nhỏ) cùng thành "ngo"; "Quận" và "Quân"; "Huế" và "Huệ".

`accent_confidence` giải quyết: khớp trên bản đã bỏ dấu, rồi **kiểm lại dấu**.

- `1,0` — dấu khớp đúng một cách viết đã biết;
- `0,5` — văn bản gốc không có dấu nào, nên không phân biệt được;
- `0,0` — văn bản gốc có dấu, và dấu đó cho ra một từ khác.

Không có bước này, một chữ "Ngô" trong tên người sẽ kéo cả khối văn bản phía sau
vào một `ADDRESS` khổng lồ.

## Không có unsafe

`crates/vietpii` dùng `#![forbid(unsafe_code)]`. Ba lớp bảo vệ cho bất biến về
span: unit test, property test (`proptest`) và fuzz (`cargo-fuzz`) — cả ba đều
khẳng định mọi span trả về cắt được bằng `&text[f.start..f.end]` mà không panic.

## Phải tuyến tính theo độ dài tài liệu

Một recognizer chạy một lần cho mỗi ứng viên. Nếu trong đó nó quét lại **toàn bộ**
token của tài liệu, chi phí thành bậc hai — và điều đó đã xảy ra thật với
recognizer địa chỉ: 2 MB tụt xuống 0,35 MB/s.

Bộ đo chất lượng **không bắt được** lỗi này, vì nó đưa vào nhiều mẫu nhỏ nên số
token mỗi tài liệu luôn bé. Nên có `tests/scaling.rs`: nó đo thời gian ở 32 KB →
512 KB và in tỷ lệ (thời gian tăng)/(kích thước tăng). Khoảng 1,0 là tuyến tính;
tiến tới 2,0 là bậc hai.

Token không chồng nhau và đã sắp theo vị trí, nên lấy các token trong một khoảng
phải dùng `partition_point` (helper `words_in` trong `address.rs`), không phải
`.iter().filter(...)`.

## Hiệu năng

Xem [`performance.md`](performance.md). Tóm tắt: bốn lỗi `O(n²)` đã sửa, rồi một
đợt **gộp các lượt quét** đưa thông lượng lên **15,6 MB/s** trên văn bản dày PII
và **≈ 50 MB/s** ở mật độ thực tế, một nhân — sát vạch mục tiêu. Chuẩn hóa
và tách token nay là một lượt, năm mẫu của `pattern.rs` dùng chung một lượt
token, và hai lượt quét toàn văn bản không cần tồn tại đã bị bỏ. Trên văn bản dày
thì khâu đắt nhất vẫn là recognizer tên người (42%). Các luật thêm sau 0.1.0 đã kéo
thông lượng xuống ≈ 34 MB/s ở mật độ thực tế.
