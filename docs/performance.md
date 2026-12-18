# Hiệu năng

```bash
cargo bench -p vietpii --bench throughput
# chi tiết từng khâu:
cargo test -p vietpii --release profile_stages -- --ignored --nocapture
```

## Số đo

MacBook Pro M1 Max, **một nhân**, chế độ chỉ-luật. Criterion báo theo MiB/s; cột
dưới đã đổi sang MB/s.

| Phép đo | MiB/s | MB/s |
|---|---:|---:|
| `analyze`, văn xuôi mật độ PII thực tế (`sparse_2mb`) | 26,66 | **28,0** |
| `analyze`, văn bản dày đặc PII, xấu nhất (`dense_2mb`) | 12,28 | 12,9 |
| `redact` + bí danh | 10,50 | 11,0 |
| chỉ khâu chuẩn hóa | 164,3 | 172,3 |
| chỉ khâu bỏ dấu | 287,4 | 301,3 |
| dựng engine | — | 0,48 µs |

Mục tiêu thiết kế là **≥ 50 MB/s mỗi nhân**. **Chưa đạt**: còn thiếu
khoảng 1,8 lần trên văn bản thực tế.

Hai khâu chuẩn hóa nhanh lên đáng kể so với bản ghi trước (152,9 → 172,3 và
255,5 → 301,3 MB/s) nhờ một lối tắt ASCII trong `strip_char`: ngữ liệu đo gần như
toàn ASCII, mà mọi phép kiểm phía dưới — dấu kết hợp, ký tự không hiện hình, phân
rã — đều trả lời "không" cho byte ASCII. Còn `analyze` thì **chậm đi** so với bản
ghi trước (32,3 → 28,0 trên văn xuôi), vì từ đó đến nay thêm vài bộ nhận và vài
cổng kiểm: `GEO_LOCATION` một mình lấy 1–2%, phần còn lại là các bản vá chính xác
trước đó. Đổi thông lượng lấy recall là đổi đúng chiều cho một công cụ che PII,
nhưng nó đi xa dần mục tiêu 50 MB/s, và mục cuối tài liệu này nói vì sao chỉ
*gộp các lượt quét* mới kéo lại được.

```bash
cargo bench -p vietpii --bench throughput
# chi tiết từng khâu:
cargo test --release -p vietpii profile_stages -- --ignored --nocapture
# canh chi phí bậc hai theo độ dài tài liệu:
cargo test --release -p vietpii --test scaling -- --ignored --nocapture
```

## Thời gian đi đâu

2,00 MB văn bản dày PII → 45 382 ứng viên, 42 222 kết quả, 47 772 lượt khớp từ
khóa, 71 650 dãy số, 358 416 token:

| Khâu | ms | MB/s | % |
|---|---:|---:|---:|
| chuẩn hóa | 13,0 | 154 | 7,8% |
| quét từ khóa (Aho–Corasick) | 10,0 | 199 | 6,0% |
| tách dãy chữ số | 6,2 | 321 | 3,7% |
| tách token | 22,4 | 89 | 13,5% |
| recognizer số | 23,1 | 87 | 13,9% |
| recognizer mẫu | 16,0 | 125 | 9,6% |
| **recognizer tên người** | **35,1** | 57 | **21,1%** |
| recognizer địa chỉ | 24,6 | 81 | 14,8% |
| giải quyết chồng lấn | 15,9 | 126 | 9,5% |
| **tổng** | **166,4** | **12,0** | |

Không khâu nào là nút thắt: từng khâu chạy 57–321 MB/s, nhưng có chín khâu nối
tiếp nhau. **Trần của kiến trúc hiện tại là khoảng 12 MB/s trên văn bản dày**, và
đạt 50 MB/s sẽ phải *gộp các lượt quét* lại chứ không tối ưu từng khâu. Khâu đắt
nhất giờ là recognizer tên người (21,1%).

Khâu `recognizer mẫu` lên 6,7 → 16,0 ms là chỗ `GEO_LOCATION` nằm, cùng với IPv6
và MAC thêm vào trước đó. Nó vẫn chạy 125 MB/s, tức vẫn không phải nút thắt.

### Vì sao không chạy regex trên toàn văn bản

Số đo cho thấy chi phí nếu làm thế, trên cùng 2 MB đó:

| Mẫu | ms nếu quét toàn văn bản | MB/s |
|---|---:|---:|
| `plate` | 59,6 | 33,6 |
| `plate_special` | 58,7 | 34,1 |
| `passport` | 60,2 | 33,2 |
| `email` | 25,0 | 80,0 |
| `url` | 0,3 | 6 124 |

Bốn mẫu đầu không có chuỗi literal nào ở đầu, nên `regex` phải chạy DFA qua từng
byte. Cộng lại hơn 200 ms — nhiều hơn cả pipeline hiện tại. Khâu `pattern` thật
chỉ mất **6,7 ms** vì nó chạy regex trên vài chục byte quanh mỗi ứng viên lấy từ
lượt quét đã có.

## Bộ nhớ: đỉnh khoảng 40 lần kích thước đầu vào

Đo bằng một `GlobalAlloc` đếm, lấy **đỉnh bộ nhớ sống** trong một lần `analyze`,
trên ngữ liệu **dày đặc PII** (27 460 kết quả cho 1,47 MB):

| byte vào | đỉnh | đỉnh / vào | số lần cấp phát | kết quả |
|---:|---:|---:|---:|---:|
| 193 066 | 7,7 MB | 41,9× | 56 818 | 3 481 |
| 386 132 | 15,0 MB | 40,6× | 113 601 | 6 922 |
| 772 264 | 29,9 MB | 40,6× | 227 144 | 13 749 |
| 1 544 527 | 59,7 MB | **40,5×** | 452 930 | 27 460 |

Hệ số **không đổi theo kích thước**, nên bộ nhớ tuyến tính. Hệ quả thực tế:

- Tài liệu vài trăm KB: không ai để ý.
- **Tài liệu 100 MB trong một lần gọi: khoảng 4 GB đỉnh.** Hãy cắt nhỏ rồi gọi
  nhiều lần, hoặc dùng `analyze_batch` với feature `parallel`.

Văn bản thưa PII thì hệ số thấp hơn, vì phần lớn chi phí đi theo *số kết quả*.

### Đặt trước dung lượng: 48,0× xuống 40,5×

Con số trước 12/2026 là **48,0×**. Thủ phạm tìm được bằng cách bắt backtrace cho
mọi lần cấp phát >= 1 MB (có khóa chống đệ quy, vì bản thân backtrace cũng cấp
phát), chứ không phải bằng suy đoán:

| nơi gọi | số lần | tổng |
|---|---:|---:|
| `RawVec<Word>::grow_one` | 1 | **30,5 MB** |
| `RawVec<DigitRun>::grow_one` | 3 | 9,6 MB |

`words()` đặt trước `hay.len() / 6`. Trên ngữ liệu này nó cho 217 405 chỗ cho
**267 369** token — hụt. Hụt không có nghĩa là phí một ít: `Vec` **nhân đôi**, nên
dung lượng nhảy lên 434 842, tức 31 MB cho 19 MB dữ liệu. `digit_runs()` thì
dùng `Vec::new()`, không đặt trước gì, nhân đôi từ 1 lên 65 536.

Cả hai nay đếm trước một lượt và đặt **cận trên**. Đây là cận trên chứ không phải
ước lượng: cả hai vòng đều có quy tắc **gộp** (nháy đơn giữa hai chữ trong tên Ê
Đê, dấu ngăn trong dãy số), và gộp chỉ làm giảm số phần tử.

| | trước | sau |
|---|---:|---:|
| đỉnh trên 1,47 MB | 70,6 MB | **59,7 MB** |
| đỉnh / vào | 48,0× | **40,5×** |
| thời gian | 104,2 ms | 107,0 ms (**+2,7%**) |

Chất lượng không đổi một chữ số nào — lúc đo là 0,975 trên dữ liệu sinh và 0,889
trên bộ viết tay; các bản vá về sau mới nâng hai số này lên 0,976 và 0,941. Test
tỷ lệ vẫn tuyến tính. Đổi 2,7% thời gian lấy 15% đỉnh bộ nhớ.

### Vì sao không chỉ sửa phép chia cho rộng tay hơn

Vì đã thử và **nó tệ hơn**. Đổi `hay.len() / 6` thành `/ 5` cho đỉnh **85,4 MB**,
cao hơn cả bản gốc 78,7 MB (đo bằng cùng bộ đo có bắt backtrace, nên nhỉnh hơn
bảng trên).

Lý do là một cái bẫy đáng ghi lại: **`hay` là văn bản đã chuẩn hóa, không phải văn
bản gốc.** Bỏ dấu biến ký tự tiếng Việt nhiều byte thành ASCII một byte, nên 1,47
MB đầu vào chỉ còn **1,30 MB** sau chuẩn hóa. `/5` của 1,30 MB là 260 886 — **vẫn
hụt** so với 267 369, và lần nhân đôi sau đó lên tới 37,6 MB, xa hơn cả `/6`.

Tỷ lệ byte-trên-token của văn bản đã chuẩn hóa phụ thuộc **mật độ dấu** của đầu
vào, thứ không đoán được từ độ dài. Mọi phép chia ở đây đều là cược; đếm thì
không. Đó là lý do chọn cách quét dù nó tốn 2,7%.

### Phần còn lại đi đâu

Sau khi sửa, các khoản lớn nhất phần lớn là **dữ liệu thật**, không phải lãng phí:

| | |
|---|---:|
| `Vec<Word>` (72 byte × 267 369 token) | 18,8 MB |
| các `Vec<Finding>` trong pipeline | 28,6 MB |
| chuỗi đã chuẩn hóa (`normalize.rs:109`) | 6,0 MB |
| đệm tạm của ba lần `sort_by` ổn định | 3 × ~3,2 MB |

Hai hướng còn lại, chưa ai thử:

- **`Word` nặng 72 byte** và có cả `start/end/nstart/nend` lẫn hai lát `&str`.
  Hai lát đó về nguyên tắc suy ra được từ các offset, tức bớt 16 byte mỗi token —
  nhưng đó là đổi thiết kế, đụng nhiều chỗ.
- **Nhiều bản sao `Vec<Finding>`**: 28,6 MB cho 27 460 kết quả là vì pipeline
  chép qua chép lại. Gộp các bước lại sẽ bớt, và cũng là việc cần cho mục tiêu
  50 MB/s.

Còn **số lần cấp phát gần như không đổi** (452 945 → 452 930): 347 211 lần trong
đó là các khối 64–127 byte cho chuỗi và `notes` của từng kết quả, và lần sửa này
không đụng tới chúng.

## Một chi phí bậc hai đã lọt qua bộ đo chất lượng

Recognizer địa chỉ từng quét lại **toàn bộ** `doc.words` cho **từng** cụm ứng
viên (`value_count`, `joined_by_a_conjunction`, `trim_trailing_bare_cue`). Chi
phí vì thế là bậc hai theo độ dài tài liệu.

Mọi số đo chất lượng vẫn **y nguyên từng chữ số** trong suốt thời gian đó, vì bộ
đo đưa vào **nhiều mẫu nhỏ** — số token mỗi tài liệu luôn bé. Lỗi chỉ hiện khi
một tài liệu lớn đi qua `analyze` một lần, và lúc hiện thì nó rất to:

| | trước | sau |
|---|---:|---:|
| 512 KB, chỉ ADDRESS | 226,6 ms | **17,2 ms** |
| 512 KB, cả bộ | 247,9 ms | **37,4 ms** |
| 2 MB, cả bộ | 5,93 s (0,35 MB/s) | **147 ms** |

Tỷ lệ (thời gian tăng)/(kích thước tăng) từ 1,87 về 0,87. Cách sửa: token không
chồng nhau và đã sắp theo vị trí, nên lấy các token trong một khoảng bằng
`partition_point` (helper `words_in`), không phải `.iter().filter(...)`.

Nên có `tests/scaling.rs`. Nó in cột tỷ lệ đó; khoảng 1,0 là tuyến tính, tiến
tới 2,0 là bậc hai. **Chạy nó khi sửa recognizer**, vì bộ đo chất lượng không
canh chỗ này.

## Những con số cũ hơn không đối chiếu được

Một bản ghi trước đó của tài liệu này nói `analyze` dày đạt 18,4 MB/s, thưa 35
MB/s, `redact` 19 MB/s — cao hơn số đo hiện tại. Phần nào của khoảng cách đó là
hồi quy thật thì **tôi không chứng minh được**, và nói thẳng là không đoán: kho
này mới có **một** commit và nó **không chứa `crates/vietpii`**, nên không có
phiên bản nào để dựng lại mà đo. Trong khoảng giữa hai lần đo, `person.rs` được
viết lại hai lần và `address.rs` một lần.

Hai chỗ chênh lớn nhất là `person-rules` (ghi chú cũ 13,2 ms, nay 33,2) và
`numeric` (10,7 → 20,6). Tôi đã thử một giả thuyết cho `person-rules` — rằng
vòng tính `mangled_caps` là bậc hai — và **số đo phủ định nó**: vòng ngoài nhảy
`i = j` qua cả dãy nên đoạn đó chạy một lần cho mỗi dãy, và bản sửa còn chậm hơn
một chút vì thêm một cấp phát. Đã trả lại bản đơn giản và ghi lý do ngay tại chỗ.

Bài học rút ra khác với bài học ở mục dưới: **commit đi, để lần sau còn có cái mà
đối chiếu.**

## Những gì đã sửa, và bài học

Bản đo đầu tiên của thư viện cho **0,35 MB/s**. (Trùng hợp khó chịu: chi phí bậc
hai ở mục trên cũng kéo 2 MB về đúng 0,35 MB/s — hai chuyện khác nhau, cùng một
con số.) Ba lỗi lúc đó:

1. **Giải quyết chồng lấn là `O(n²)`.** So từng cặp kết quả. Một file 2 MB có
   hơn 40 000 kết quả, thành 1,6 tỷ phép so. Thay bằng một lượt quét sau khi sắp
   xếp cộng `BTreeMap`: 5,9 giây → 0,41 giây.
2. **Cửa sổ từ khóa quét lại từ đầu danh sách** cho mỗi ứng viên — cũng là
   `O(n²)`. Thay bằng tìm nhị phân.
3. **Regex quét toàn bộ văn bản.** `IPV4`, `PLATE`, `PASSPORT` không có chuỗi
   literal nào ở đầu mẫu, nên `regex` phải chạy DFA qua từng byte, khoảng 33 MB/s
   mỗi mẫu — bốn mẫu như thế chiếm **73%** thời gian. Thay bằng: lấy ứng viên từ
   lượt quét một lần đã có sẵn (vị trí `@`, dãy chữ số, token), rồi chỉ chạy regex
   trên vài chục byte quanh mỗi ứng viên. 277 ms → 5,7 ms, và **chất lượng không
   đổi một chữ số nào**.

Bài học đáng ghi lại: *bỏ bớt lần cấp phát bộ nhớ chỉ đem lại 10%, còn bỏ bớt
một lượt quét toàn văn bản đem lại 50 lần.* Lần tối ưu đầu tiên của tôi nhắm vào
chỗ sai, và chỉ có số đo mới chỉ ra được điều đó.

## Chạy song song

Feature `parallel` dùng rayon cho `analyze_batch`. Trên máy 10 nhân, bộ đo chất
lượng xử lý 2,57 MB trong 41 ms — khoảng **63 MB/s** tổng cộng. Chỉ số trong kế
hoạch là *mỗi nhân*, nên con số này không thay thế được nó, và nó cũng không nói
gì về tốc độ một nhân.

## Đạt 50 MB/s sẽ cần gì

Gộp chuẩn hóa, tách token và tách dãy chữ số thành **một** lượt (ba lượt hiện
nay đọc cùng một bộ nhớ ba lần, cộng lại 41,6 ms = 25% thời gian), và cho
recognizer tên người/địa chỉ dùng chung một lượt quét thay vì mỗi cái một lượt
(cộng lại 59,7 ms = 36%). Ước tính 2–2,5 lần. Đây là việc của 0.2;
không nên làm trước khi kiến trúc nhận diện đã ổn định, vì gộp lượt quét làm mã
khó sửa hơn hẳn.
