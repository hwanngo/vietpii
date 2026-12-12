# Fuzzing

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
cargo +nightly fuzz run analyze -- -max_total_time=600
```

CI chạy cả ba target 10 phút mỗi target, nhưng **chỉ khi bấm tay**
(`.github/workflows/fuzz.yml` → Run workflow). Trước đây có lịch chạy 03:00 UTC
hằng đêm; đã bỏ, vì fuzz chạy nền mà không ai đọc kết quả thì không khác gì
không chạy, mà vẫn tốn phút Actions. Khi nào có người theo dõi kết quả thật thì
bật `schedule` lại.

Dù chạy bằng cách nào, CI cũng **giữ corpus giữa các lần chạy** — fuzz bắt đầu
lại từ số không mỗi lần thì chỉ dò mãi phần nông nhất của không gian đầu vào.
Con số 2,38 triệu lượt trong README là của lần chạy gần nhất, không phải con số
tự lớn lên theo ngày.

## Ba target

| Target | Bất biến được canh |
|---|---|
| `analyze` | mọi span cắt được bằng `&text[f.start..f.end]`, nằm trên biên ký tự, đã sắp xếp, không chồng lấn, điểm trong `[0,1]` |
| `normalize` | bảng ánh xạ vị trí không bao giờ sinh ra span không hợp lệ, theo cả hai chiều |
| `redact_roundtrip` | `restore()` trả lại đúng văn bản gốc **khi** `is_byte_exact()` đúng |

## Lần chạy mới nhất

Mỗi target 60 giây, trên aarch64-apple-darwin, sau đợt sửa 11/12/2026:

| Target | Lượt chạy | Sập |
|---|---:|---|
| `analyze` | 472 768 | không |
| `normalize` | 1 611 246 | không |
| `redact_roundtrip` | 291 933 | không |

Tổng **2,38 triệu** lượt (60 giây mỗi target), không có panic nào. Lần chạy dài
hơn trước đó — 100 giây mỗi target, 5,37 triệu lượt — cũng sạch.

## Chỗ chưa có target

`decode_percent_encoding` đi qua **cùng** `Normalized` mà target `normalize`
canh, nhưng target đó dựng `Normalized::new`, tức **nhánh không giải mã**. Nhánh
giải mã chỉ có unit test (`crates/vietpii/tests/percent.rs`, 5 test), **chưa có
fuzz**. Đó là nhánh đọc byte thô và gọi `from_utf8`, nên nó đáng được fuzz.

## Vì sao `redact_roundtrip` phải có điều kiện

`Operator::Pseudonymize` cấp bí danh theo **giá trị**, không theo cách viết. Nên
`"0912345678 +84912345678"` — hai cách viết của cùng một số — che thành
`"<PHONE_1> <PHONE_1>"`, và khôi phục ra `"0912345678 0912345678"`: **đúng giá
trị, khác byte**.

Property test đầu tiên của tôi khẳng định khôi phục luôn đúng từng byte, và fuzz
tìm ra ngay. Đó là **test sai, không phải code sai** — cho cùng một số hai bí
danh khác nhau thì LLM sẽ coi đó là hai người. `is_byte_exact()` cho biết trường
hợp nào khôi phục được đúng byte, và cả property test lẫn fuzz target giờ đều hỏi
nó trước.

## Khi fuzz tìm ra lỗi

Đầu vào làm sập được ghi vào `fuzz/artifacts/<target>/`. Chạy lại một ca:

```bash
cargo +nightly fuzz run analyze fuzz/artifacts/analyze/crash-<hash>
```

Thêm nó thành unit test trong `crates/vietpii/tests/documents.rs` **trước khi** sửa.
