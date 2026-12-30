# Hiệu năng

```bash
cargo bench -p vietpii --bench throughput
# chi tiết từng khâu:
cargo test -p vietpii --release profile_stages -- --ignored --nocapture
```

## Số đo

MacBook Pro M1 Max, **một nhân**, chế độ chỉ-luật. Criterion báo theo MiB/s; cột
dưới đã đổi sang MB/s.

| Phép đo (2026-12-25) | MiB/s | MB/s | 0.1.0 (MB/s) |
|---|---:|---:|---:|
| `analyze`, văn xuôi mật độ PII thực tế (`sparse_2mb`) | 32,1 | **≈ 34** | ≈ 60 |
| `analyze`, văn bản dày đặc PII, xấu nhất (`dense_2mb`) | 9,4 | 9,9 | 17,8 |
| `redact` + bí danh | 8,6 | 9,0 | 15,7 |
| chuẩn hóa cộng tách token | 164,3 | 172,2 | 174,0 |
| chỉ khâu bỏ dấu | 442,4 | 463,9 | 466,4 |
| dựng engine | — | 0,48 µs | 0,48 µs |

Mục tiêu thiết kế là **≥ 50 MB/s mỗi nhân**. 0.1.0 đạt; bản hiện tại **không còn đạt**, vì
các luật tên và địa chỉ thêm sau đó phải xét nhiều từ hơn. Xem mục cuối trang.

```bash
cargo bench -p vietpii --bench throughput
# chi tiết từng khâu:
cargo test --release -p vietpii profile_stages -- --ignored --nocapture
# canh chi phí bậc hai theo độ dài tài liệu:
cargo test --release -p vietpii --test scaling -- --ignored --nocapture
```

## Thời gian đi đâu

2,00 MB văn bản dày PII → 47 440 ứng viên, 43 469 kết quả, 47 428 lượt khớp từ
khóa, 73 606 dãy số, 359 698 token (2026-12-25):

| Khâu | ms | MB/s | % | 0.1.0 (ms) |
|---|---:|---:|---:|---:|
| chuẩn hóa **+ tách token** | 16,9 | 118 | 8,6% | 18,5 |
| quét từ khóa (Aho–Corasick) | 13,3 | 151 | 6,7% | 10,0 |
| tách dãy chữ số | 7,8 | 255 | 4,0% | 6,1 |
| dựng danh sách token | 2,5 | 810 | 1,3% | 2,4 |
| recognizer số | 30,8 | 65 | 15,6% | 22,6 |
| recognizer mẫu | 12,5 | 160 | 6,3% | 8,3 |
| **recognizer tên người** | **83,0** | 24 | **42,1%** | 33,5 |
| recognizer địa chỉ | 28,0 | 71 | 14,2% | 20,6 |
| giải quyết chồng lấn | 2,2 | 897 | 1,1% | 16,1 |
| **tổng** | **197,0** | **10,2** | | 138,2 |

Khâu đắt nhất là recognizer tên người. Bên trong nó không còn dòng nào chiếm quá vài phần
trăm: chi phí nằm rải ở số luật phải hỏi cho mỗi từ.

Bảng này là văn bản **dày PII**, nơi phần lớn thời gian nằm ở các recognizer. Mục
tiêu 50 MB/s đo trên văn xuôi mật độ thực tế, nơi phân bố khác hẳn: ở đó các
recognizer gần như không có gì để làm, nên tiền xử lý chiếm 59% thời gian. Đó là
lý do phép gộp ở mục dưới lãi nhiều trên văn xuôi (+80%) mà chỉ lãi 25% ở đây.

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

```bash
cargo test --release -p vietpii --test memory -- --ignored --nocapture
```

Đo bằng một `GlobalAlloc` đếm, lấy **đỉnh bộ nhớ sống** trong một lần `analyze`,
trên ngữ liệu **dày đặc PII**:

| byte vào | đỉnh | đỉnh / vào | số lần cấp phát | kết quả |
|---:|---:|---:|---:|---:|
| 193 106 | 9,5 MB | 49,1× | 80 918 | 3 553 |
| 386 182 | 15,9 MB | 41,3× | 111 673 | 7 066 |
| 772 139 | 31,9 MB | 41,3× | 223 320 | 14 098 |
| 1 544 128 | 63,8 MB | **41,3×** | 445 807 | 28 069 |

Hệ số **không đổi theo kích thước** từ 386 KB trở lên, nên bộ nhớ tuyến tính.
Hàng đầu cao hơn vì các bảng tra tĩnh (từ điển, automaton) được dựng lười trong
lần gọi đầu tiên và tính vào đỉnh của nó.

Bản ghi trước là **40,5×** (59,7 MB cho 1,54 MB). Phần chênh phần lớn là ngữ
liệu: bộ sinh đổi từ lúc đó nên cùng kích thước nay cho 28 069 kết quả thay vì
27 460, mà đỉnh đi theo **số kết quả**. Phần còn lại là `Vec<TokenSpan>` của lượt
gộp; để nó sống hết lần gọi thì đỉnh lên **45,4×**, nên nơi gọi thả nó ngay sau
khi dựng xong `Vec<Word>` (xem `Normalized::scan`). Mục 44 của
`docs/verification.md` ghi lại chỗ này — và ghi cả việc bộ đo này trước đây là
một đoạn dùng-một-lần rồi xoá đi, nên con số 40× đã trôi 12% mà không có gì báo.
Nay nó ở lại trong `tests/memory.rs`.

Lượt đồng hiện diện (mục 46) sau đó hạ hệ số xuống **41,3×** và nâng số lần cấp
phát thêm 0,9%: nó cấp một `Vec<usize>` chứa vị trí các neo, nhưng chỉ khi văn
bản có **cả** neo lẫn ứng viên dưới ngưỡng.

Hệ quả thực tế:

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

Cả hai lúc ấy đếm trước một lượt và đặt **cận trên**. Đây là cận trên chứ không
phải ước lượng: cả hai vòng đều có quy tắc **gộp** (nháy đơn giữa hai chữ trong
tên Ê Đê, dấu ngăn trong dãy số), và gộp chỉ làm giảm số phần tử.

Lượt đếm trước của `words()` **không còn**: phép gộp ở mục dưới tìm biên token
ngay trong lượt chuẩn hóa, nên `Vec<Word>` nay đặt trước con số **đúng**, không
phải cận trên. `digit_runs()` vẫn đếm trước như mô tả ở đây.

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
  nhưng đó là đổi thiết kế, đụng khoảng 70 chỗ. Lượt gộp nay dựng trước một
  `Vec<TokenSpan>` 20 byte mỗi token rồi mới cắt lát thành `Vec<Word>`, nên biên
  token đã nằm ở dạng gọn; thứ còn thiếu chỉ là cho recognizer đọc thẳng dạng ấy.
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

## Gộp các lượt quét: dự đoán sai ở đâu, và lãi thật ở đâu

Bản ghi trước của mục này dự đoán **2–2,5 lần** từ hai việc: gộp chuẩn hóa, tách
token và tách dãy chữ số thành một lượt, rồi cho recognizer tên người và địa chỉ
dùng chung một lượt. Kết quả thật là **1,80 lần** trên văn xuôi (27,7 → ≈ 50
MB/s) và **1,25 lần** trên văn bản dày — nhưng gần như **không** từ hai việc ấy.
Dự đoán đúng về việc cần làm, sai về lý do.

Đo trên 2 MB văn xuôi, trước khi sửa, để biết thời gian thật sự nằm đâu:

| Khâu | ms | % |
|---|---:|---:|
| tách token | 22,6 | 31% |
| chuẩn hóa | 12,8 | 17% |
| recognizer mẫu | 11,1 | 15% |
| recognizer tên người | 8,8 | 12% |
| recognizer địa chỉ | 7,2 | 10% |
| quét từ khóa | 5,7 | 8% |
| tách dãy chữ số | 1,9 | 3% |
| recognizer số | 1,4 | 2% |

**Tiền xử lý chiếm 59%**, không phải 25% như bản ghi cũ nói — con số cũ đo trên
văn bản dày, nơi các recognizer lấn át. Mục tiêu 50 MB/s thì đo trên văn xuôi.
Đo sai ngữ liệu là sai ngay chỗ để nhìn.

### Gộp chuẩn hóa với tách token: tự nó không lãi gì

Hai khâu ấy duyệt đúng một dãy ký tự, nên gộp lại là đúng. Gộp xong: `words`
22,6 → 1,1 ms, còn `normalize` 12,8 → 35,4 ms. Tổng **35,4 → 36,5**. Tệ hơn.

Cái gộp lại đem đến thứ khác: nó **phơi ra** thủ phạm. Hai cờ `capitalized` và
`all_caps` hỏi `char::is_uppercase` và `char::is_alphabetic` trên ký tự **gốc**,
tức ký tự còn dấu. Với ASCII hai hàm ấy là hai phép so sánh; với `ễ`, `ầ`, `ộ`
chúng là một phép tìm nhị phân trong bảng Unicode. Văn xuôi tiếng Việt có khoảng
ba phần mười ký tự mang dấu.

Bỏ hẳn phép tính cờ: `normalize` 35,4 → 13,8 ms. **14,9 ms nằm ở đó**, tức 20%
toàn bộ thời gian phân tích, cho hai bit thông tin mỗi token.

Chỗ sửa thì sẵn có: `strip_char` vốn đã tính ra **dạng cơ sở** của ký tự trên
đường bỏ dấu — `Ễ` ra `E`, `Ａ` ra `A` — và dạng ấy gần như luôn là ASCII. Tách
nó thành `strip_char_cased` trả về cả cặp, rồi hỏi hoa/thường trên dạng cơ sở:
`normalize` về **14,9 ms**, và tổng 73,6 → 54,3 ms.

Bản cũ cũng trả giá này, chỉ là trong `words` chứ không trong `normalize`. Phép
gộp không sửa nó; phép gộp làm nó hiện ra.

Một cái bẫy trong lúc sửa, đã có test canh: `Đ` không phân rã được nên nó đi qua
một nhánh riêng, mà nhánh ấy trả thẳng `'d'` — mất sạch hoa/thường. Nếu để
nguyên thì `capitalized` của `Đặng` thành `false`, `name_shaped` trả `false`, và
**mọi cái tên mở đầu bằng Đ biến khỏi kết quả** mà không một test nào khác đỏ.
Xem `case_flags_survive_the_diacritics`.

### Recognizer tên người và địa chỉ: không có lượt nào để chung

Hai bộ này không quét cùng một thứ. `person` đi theo **dãy token**, `address`
chạy một Aho–Corasick **riêng** trên chuỗi chuẩn hóa rồi gom cụm. Ghép chúng lại
không phải là gộp một lượt, mà là viết lại cả hai.

Cái đáng sửa ở `person` nằm chỗ khác: nó dò một **cửa sổ** token chỉ để biết văn
bản có bị máy làm hỏng chữ hoa không ("nhUNG"), và cửa sổ ấy chạy tới hết cụm
liền mạch dấu cách — tức cả câu. Mỗi chữ hoa đầu câu kéo theo một lượt đi hết câu
rồi vứt đi. Câu trả lời nay tính một lần cho cả văn bản, ngay trong lượt gộp
(`Normalized::any_internal_caps`), và không văn bản nào hỏng chữ hoa thì không cửa
sổ nào có. `person` 8,8 → 5,7 ms.

Hoãn việc dò lại tới đúng lúc cần thì **không** ăn thua — đã thử trước, lãi 0,06
ms — vì `j` dừng ngay ở token thứ hai và hỏi ngay.

### Hai lượt quét toàn văn bản không cần tồn tại

Tìm trong lúc đo, không phải trong kế hoạch:

- **`ipv6_addresses` phân loại từng byte** của cả văn bản, với tập ứng viên là
  hex + `:` + `.`. Mà `a`–`f` vừa là chữ số hex vừa là chữ cái rất thường gặp
  trong tiếng Việt, nên nó dựng một ứng viên ở gần như mọi từ rồi vứt đi:
  **7,9 ms**, nhiều hơn tất cả các mẫu còn lại của `pattern.rs` cộng lại.
  `is_ipv6_address` đòi ít nhất hai dấu hai chấm, nên mọi địa chỉ đều mọc ra được
  từ một dấu hai chấm. Đổi sang `match_indices(':')`: **0,16 ms**.
- **`pattern.rs` duyệt danh sách token năm lần**, mỗi mẫu một lượt. `Word` nặng
  72 byte và 2 MB có 358 nghìn token, tức 26 MB mỗi lượt, 130 MB cho năm lượt —
  cho một việc mà mỗi mẫu chỉ cần vài byte đầu của token. Gộp thành một lượt:
  `pattern` 11,1 → 9,4 ms, rồi cùng với bản vá IPv6 còn **5,6 ms**. Cổng vào của
  năm mẫu loại trừ nhau gần hết, nên vòng chung không nặng hơn một vòng riêng.

Và một phép cấp phát trên đường nóng: `address::find_signals` dựng một `Vec<&str>`
cho **mỗi lần khớp** chỉ để gọi `accent_confidence`, trong khi bản
`accent_confidence_prepared` — vốn có sẵn, viết đúng cho việc này — không cấp
phát gì và nhận thẳng `&[String]`. Dạng bỏ dấu mà nó cần chính là đoạn vừa khớp
trên chuỗi chuẩn hóa. `address` 7,2 → 6,4 ms.

### Tổng kết

| | ms / 2 MB văn xuôi | MB/s |
|---|---:|---:|
| trước | 73,6 | 28,5 |
| gộp chuẩn hóa + tách token | 68,2 | 30,8 |
| hỏi hoa/thường trên dạng cơ sở | 54,3 | 38,6 |
| gộp năm lượt token của `pattern` | 52,7 | 39,8 |
| `any_internal_caps` cho cả văn bản | 50,2 | 41,8 |
| IPv6 mọc từ dấu hai chấm | 46,4 | 45,2 |
| `accent_confidence_prepared` | 45,6 | 45,9 |

Dòng thứ hai đã gồm cả `#[inline(always)]` cho hàm nhận ký tự và một lần đặt
trước dung lượng cho danh sách biên token; thiếu hai thứ đó thì phép gộp **lỗ**,
73,6 → 76,7 ms.

Cột này đo bằng một bộ đo dùng-một-lần trên ngữ liệu thưa, lặp 20 lần mỗi khâu —
`profile_stages` của kho chỉ đo ngữ liệu dày. Con số chính thức ≈ 50 MB/s là của
Criterion, đo kỹ hơn, nên hai cột không trùng khít.

Độ chính xác **không đổi một chữ số nào** ở cả hai bộ đánh giá: dữ liệu sinh
0,977 / 0,974 / 0,976, bộ viết tay micro 0,961 / 0,928 / 0,944, macro F1 0,919
(số của **lúc ấy**; mục 46 sau đó đưa bộ viết tay lên 0,948 / macro 0,936).
Test tỷ lệ vẫn tuyến tính.

### Còn lại gì

Hai khâu Aho–Corasick vẫn là **hai lượt riêng** trên cùng chuỗi chuẩn hóa:
`Context::scan` (5,7 ms) và `address::find_signals`. Gộp chúng là phép gộp lớn
cuối cùng còn lại, và cũng là phép rủi ro nhất: hai automaton dùng `MatchKind`
khác nhau — `Standard` cho phép khớp chồng lấn, `LeftmostLongest` cho địa chỉ —
nên gộp lại đòi tự cài lại phép chọn leftmost-longest. Đó là loại thay đổi làm
lệch độ chính xác một cách lặng lẽ. **Chưa làm, và không nên làm chỉ để lấy thêm
vài phần trăm khi đã chạm vạch.**

Bảng ánh xạ byte-sang-byte của `Normalized` tốn 8 byte cho mỗi byte văn bản đã
chuẩn hóa (`starts` và `ends`, mỗi cái một `u32`). Trên 2 MB là 16 MB ghi vào bộ
nhớ, và khoảng 7,4 ms trong số 14,9 ms của khâu chuẩn hóa là nó cùng danh sách
token. Nay mà phép tra chính — mỗi token một lần — đã biến mất cùng phép gộp,
bảng ấy chỉ còn được dùng thưa thớt, nên một dạng nén (chỉ ghi chỗ ánh xạ **lệch**
khỏi đồng nhất) có thể rẻ hơn. Chưa đo, và nó đổi `to_original` từ O(1) sang
O(log n).

## Từ khóa chạy trên DFA, và so dấu không chuẩn hóa lại (2026-12-21)

Hai bảng Aho-Corasick (từ khóa ngữ cảnh, tín hiệu địa chỉ) mặc định dựng thành NFA
gọn. Lấy mẫu thời gian chạy trên văn xuôi cho thấy riêng hai bảng ấy chiếm khoảng
22%, và phép NFC lặp lại mỗi lần so dấu chiếm khoảng 9%. Bảng nhỏ, nên dựng thẳng
DFA; chữ Latin dựng sẵn thì vốn đã ở dạng NFC, nên bỏ qua phép chuẩn hóa.

| `cargo bench`, 2 MiB | Trước | Sau |
|---|---|---|
| Dày PII | 139,5 ms | 122,5 ms (−12,2%) |
| Thưa PII | 43,9 ms | 37,1 ms (−15,4%), ≈ 56,5 MB/s |

Giá phải trả, đo bằng CLI trên một câu ngắn: khởi động 4,7 → 5,6 ms, bộ nhớ 5,8 →
6,4 MB. Kết quả trên 1.800 văn bản thật không khác một chỗ nào.

## Bốn chỗ tốn thời gian mà không ai để ý (2026-12-22)

Lấy mẫu CPU rồi quy về từng dòng mã (`sample` cộng `atos -i`), vì phần lớn thời gian nằm
trong một hàm đã gộp nhiều hàm con.

| Thay đổi | Thưa | Dày |
|---|---:|---:|
| Trước | 41,5 ms | 134,0 ms |
| Bỏ dấu bằng bảng tra tính sẵn; lối riêng cho ASCII trong vòng chuẩn hóa | 35,4 | 129,9 |
| Tìm `P5`, `Q7` từ các dãy số, không duyệt mọi từ; sắp chỉ số thay vì sắp bản ghi | 34,9 | 127,3 |
| Chỉ xếp hạng trong từng nhóm kết quả chồng nhau, không sắp cả danh sách | 34,2 | 116,5 |

Số tốt nhất của mỗi lần chạy, 2 MiB. Criterion xác nhận: thưa −17,0%, dày −13,1%.

**Kết quả không đổi một byte nào**: đầu ra JSON, gồm cả điểm và lời giải thích, giống hệt
bản trước trên 55 MB (văn bản thật, bộ viết tay, bộ sinh, và văn bản bị làm hỏng ngẫu nhiên),
hơn 1,2 triệu kết quả. Bảng tra được test đối chiếu với cách tính cũ trên toàn bộ Unicode.

## Lấy lại một phần tốc độ sau các luật mới (2026-12-25)

Các luật thêm sau 0.1.0 (mục 85–87 của `verification.md`) làm chậm khoảng hai đến gần bốn lần. Lấy mẫu
CPU cho thấy phần lớn là làm lại một việc cho mỗi từ, không phải bản thân luật:

- hạ chữ thường và chuẩn hóa NFC một từ rồi mới so, dù dạng bỏ dấu có sẵn đã đủ để loại;
- dò cả danh sách từ dẫn và họ hiếm cho mỗi từ, nay hỏi một bảng bit trước;
- đọc nhãn bên trái cho cả những từ không phải họ và không đứng sau dấu nào;
- tách cột một dòng không có dấu ngăn nào; xét mọi dòng phía trên trong khi chỉ cần dòng cuối;
- tìm số hộ chiếu cũ và mới bằng cách duyệt mọi kết quả, nay tìm nhị phân.

Đo bằng CLI, một nhân, gồm cả khởi động (khoảng 5 ms), số tốt nhất của năm lần:

| Đầu vào | 0.1.0 | Trước | Sau |
|---|---:|---:|---:|
| Văn xuôi không có PII, 2,5 MB | 58,6 ms | 183,7 | **86,8** |
| Wikipedia, 0,74 MB | 34,9 | 114,4 | **48,6** |
| Wikipedia viết thường, 0,74 MB | 29,6 | 113,4 | **44,5** |
| Bộ 10.000 đoạn, 2,1 MB | 153,7 | 373,1 | **227,5** |
| Bảng tên, năm sinh, số giấy tờ, 1,1 MB | 110,1 | 227,0 | **162,0** |

**Kết quả không đổi:** đầu ra JSON, gồm điểm và lời giải thích, giống hệt bản trước trên 8.140 văn bản
(15,9 triệu ký tự; có bản viết thường, viết hoa, bỏ dấu, tách dấu, và bị làm hỏng ngẫu nhiên), ở cả ngưỡng
mặc định lẫn ngưỡng 0,1.

**Vẫn chậm hơn 0.1.0** khoảng 1,4–1,5 lần theo bảng này, 1,6 lần theo Criterion. Phần còn lại là việc thật của các luật mới; muốn nhanh hơn nữa
thì phải bỏ bớt luật.

## Câu đầu tiên của một tiến trình (2026-12-29)

Câu đầu mất khoảng 5 ms, câu thứ hai 0,05 ms: phần chênh là dựng 44 bảng `LazyLock`. Đo riêng từng bảng thì
hai bảng từ khóa dạng DFA và năm biểu thức chính quy chiếm khoảng 70%.

- DFA dựng lâu gấp ba NFA, mà chỉ có lời khi văn bản nhiều. `context::Matcher` dùng NFA cho 128 KB đầu tiên
  của tiến trình, rồi mới dựng DFA. Một văn bản dài hơn thế thì vào thẳng DFA.
- `\d` trong `regex` nhận chữ số của mọi hệ chữ, nên `\d{4,9}` nở ra rất lớn. Các mẫu ngày, tọa độ và biển xe
  máy nay viết `[0-9]`, và chỉ được dựng khi hình dạng quanh con số đã khớp.
- Từ điển tên không còn chuẩn hóa mỗi từ hai lần.

| Dòng lệnh, một câu | Trước | Sau |
|---|---:|---:|
| Cả tiến trình | 7,7 ms | 4,9 ms |
| Đỉnh bộ nhớ | 8,5 MB | 5,8 MB |

Kết quả không đổi trên khoảng 148.000 văn bản, khi chỉ dùng NFA cũng như khi dùng cả hai.
