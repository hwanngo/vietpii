# Đo chất lượng

## Chạy

```bash
cargo run --release -p vietpii-eval -- -n 20000 --seed 42
```

Thêm `--show-mistakes 20` để xem những ca sai cụ thể, `--md` để xuất bảng
Markdown, `--baseline eval/baseline.json` để so với lần đo trước.

## Kết quả hiện tại

Hai bộ đo, và **phải đọc cả hai**: dữ liệu sinh để chặn hồi quy trên diện rộng,
bộ viết tay để biết con số thật.

### Dữ liệu sinh — 20 000 mẫu, seed 42

Ngưỡng 0,40, **chỉ dùng luật** (không có mô hình), 18 thực thể trong bộ che sẵn:

| Thực thể | Vàng | P | **R** | F1 | R (khớp phần) |
|---|---:|---:|---:|---:|---:|
| NATIONAL_ID | 3 082 | 1,000 | **1,000** | 1,000 | 1,000 |
| PERSONAL_TAX_ID | 431 | 1,000 | **1,000** | 1,000 | 1,000 |
| OLD_ID_CARD | 603 | 1,000 | **1,000** | 1,000 | 1,000 |
| PASSPORT | 1 048 | 1,000 | **1,000** | 1,000 | 1,000 |
| PHONE | 8 532 | 1,000 | **1,000** | 1,000 | 1,000 |
| EMAIL | 2 225 | 1,000 | **1,000** | 1,000 | 1,000 |
| IP_ADDRESS | 895 | 1,000 | **1,000** | 1,000 | 1,000 |
| BANK_CARD | 468 | 1,000 | **1,000** | 1,000 | 1,000 |
| BANK_ACCOUNT | 1 373 | 1,000 | **0,999** | 1,000 | 0,999 |
| DRIVER_LICENSE | 292 | 1,000 | **1,000** | 1,000 | 1,000 |
| DATE_OF_BIRTH | 1 714 | 1,000 | **1,000** | 1,000 | 1,000 |
| DEVICE_ID | 647 | 1,000 | **1,000** | 1,000 | 1,000 |
| SOCIAL_INSURANCE | 232 | 1,000 | **1,000** | 1,000 | 1,000 |
| HEALTH_INSURANCE | 447 | 1,000 | **1,000** | 1,000 | 1,000 |
| LICENSE_PLATE | 1 847 | 1,000 | **1,000** | 1,000 | 1,000 |
| PERSON | 14 419 | 0,989 | **0,989** | 0,989 | 1,000 |
| ADDRESS | 6 165 | 1,000 | **0,998** | 0,999 | 0,999 |
| GEO_LOCATION | 1 854 | 1,000 | **1,000** | 1,000 | 1,000 |
| **micro** | **46 274** | **0,996** | **0,996** | **0,996** | **1,000** |

macro F1 0,999 · macro recall 0,999

Bộ sinh được mở rộng ở 0.1.0: thêm các cách chia nhóm số người ta vẫn viết
(`+84 912345678`, `0912 34 56 78`, `(028) 3812 4477`) và các mẫu câu có con số khác đứng sát
giá trị. Trên cùng dữ liệu này rc.5 được micro F1 **0,954**, `PHONE` recall **0,879**; bộ
sinh cũ cho nó 0,976 và 0,998, tức không thấy các lỗi ấy. Số của hai đợt không so trực tiếp
với nhau được.

### Bộ viết tay — 444 mẫu, 553 nhãn

`eval/external/` là văn bản viết tay, gồm một file 96 dòng **mẫu âm** (không có
nhãn nào, chỉ để bắt báo thừa).

#### Định dạng

Nhãn viết là `[[ENTITY|giá trị]]`. Dòng bắt đầu bằng `#` là chú thích.

**Mặc định mỗi dòng là một mẫu**, và một mình quy ước ấy khiến bộ đo *không thể*
đo ngữ cảnh trải nhiều dòng. Một cái bảng bị xé thành những hàng rời, không hàng
nào còn dòng tiêu đề:

```
| STT | Nhân viên | Ngày sinh | BHXH | GPLX |        ← mẫu 1
| 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |       ← mẫu 2, không còn tiêu đề
```

Mẫu 2 đứng một mình **không chứa** dấu hiệu nào nói cột thứ tư là bảo hiểm xã
hội. Nhãn vàng ở đó đòi thông tin mà chính mẫu không mang — không bộ nhận nào
đạt được, dù đúng đến đâu, nên `0309887766` ra `PHONE` và bị tính hai lần: một
lần bỏ sót `SOCIAL_INSURANCE`, một lần báo thừa `PHONE`.

Bọc trong `<<<` và `>>>` thì cả khối thành **một mẫu**:

```
<<<
| STT | Nhân viên | Ngày sinh | BHXH | GPLX |
| 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |
>>>
```

Đánh dấu tường minh chứ không gộp theo dòng trống: gộp theo dòng trống sẽ đổi
nghĩa mọi file sẵn có cùng lúc, còn cách này chỉ đổi chỗ nào bọc. `<<<` không có
`>>>` đóng lại là lỗi, không phải im lặng bỏ qua.

Cùng một lẽ ấy áp cho **biểu mẫu xuống dòng**, nơi nhãn của mỗi trường nằm ở
dòng trên giá trị:

```
Số căn cước:
048901234567        ← cắt theo dòng thì mẫu này không mang dấu hiệu nào
```

`03-messy.txt` có một khối như thế, và một dòng trong đó nói thẳng ra điều ấy —
"Số tài khoản ghi ở dòng dưới". Bọc lại thì ba nhãn vốn không thể đạt được trở
nên đạt được (`NATIONAL_ID`, `DATE_OF_BIRTH`, `BANK_ACCOUNT`); **số nhãn không
đổi, vẫn 553**, chỉ số mẫu giảm vì 14 dòng gộp thành 2 khối.

Ngược lại, các ca "bản fax làm số căn cước đứt thành …" trong cùng file thì
**không** được bọc: ở đó mỗi mảnh là một mẫu thật, và việc nó cụt chính là đề
bài. Quy tắc phân biệt: bọc khi các dòng là **một** văn bản gốc; để rời khi mỗi
dòng là một văn bản đã bị cắt.

```bash
cargo run --release -p vietpii-eval -- --external eval/external
```

| Thực thể | Vàng | P | **R** | F1 | F1 (khớp phần) |
|---|---:|---:|---:|---:|---:|
| NATIONAL_ID | 39 | 0,971 | **0,872** | 0,919 | 0,919 |
| PERSONAL_TAX_ID | 8 | 1,000 | **0,625** | 0,769 | 0,769 |
| OLD_ID_CARD | 8 | 1,000 | **1,000** | 1,000 | 1,000 |
| PASSPORT | 9 | 1,000 | **0,889** | 0,941 | 0,941 |
| PHONE | 83 | 0,965 | **0,988** | 0,976 | 0,976 |
| EMAIL | 32 | 1,000 | **1,000** | 1,000 | 1,000 |
| IP_ADDRESS | 11 | 0,917 | **1,000** | 0,957 | 0,957 |
| BANK_CARD | 10 | 0,909 | **1,000** | 0,952 | 0,952 |
| BANK_ACCOUNT | 21 | 0,947 | **0,857** | 0,900 | 0,900 |
| DRIVER_LICENSE | 14 | 1,000 | **0,857** | 0,923 | 0,923 |
| DATE_OF_BIRTH | 29 | 1,000 | **0,966** | 0,982 | 0,982 |
| DEVICE_ID | 16 | 1,000 | **1,000** | 1,000 | 1,000 |
| SOCIAL_INSURANCE | 13 | 1,000 | **0,846** | 0,917 | 0,917 |
| HEALTH_INSURANCE | 10 | 1,000 | **1,000** | 1,000 | 1,000 |
| LICENSE_PLATE | 24 | 0,917 | **0,917** | 0,917 | 0,917 |
| PERSON | 181 | 0,961 | **0,950** | 0,956 | 0,989 |
| ADDRESS | 45 | 0,956 | **0,956** | 0,956 | 1,000 |
| **micro** | **553** | **0,967** | **0,944** | **0,955** | **0,970** |

macro F1 0,945 · macro recall 0,925

### Hai bảng nói hai chuyện khác nhau

| | dữ liệu sinh | bộ viết tay |
|---|---|---|
| PERSON F1 | 0,989 | **0,956** |
| ADDRESS F1 | 0,999 | **0,956** |
| micro F1 | 0,996 | **0,955** |
| macro F1 | 0,999 | **0,945** |
| precision micro | 0,996 | 0,967 |
| recall micro | 0,996 | **0,944** |

Dữ liệu sinh nói **tốt hơn thực tế**, vì bộ sinh bốc tên, địa danh và định dạng
từ **chính những từ điển mà bộ nhận dùng** — nó không thấy được thứ nó không
biết. Khoảng cách nằm gần hết ở **recall** (0,996 so với 0,944): văn bản thật có
những dạng bộ sinh không tạo ra — viết hoa toàn bộ, hoa-thường lẫn, mã hóa URL,
tên dán liền địa chỉ do lỗi ghép cột. Precision thì gần nhau và file mẫu âm đạt
1,000, tức **không báo thừa**.

**Điều dễ bị bỏ qua: thực thể có cấu trúc cũng tụt, và tụt mạnh hơn PERSON.** Trên
dữ liệu sinh chúng đạt 1,000 vì bộ sinh viết chúng đúng khuôn. Trên bộ viết tay,
`PERSONAL_TAX_ID` recall **0,625**, `SOCIAL_INSURANCE` **0,846**,
`DRIVER_LICENSE` **0,857**, `PASSPORT` **0,889** — vì văn bản thật viết chúng theo những
cách mẫu không bắt: dán liền số khác, thiếu từ khóa ngữ cảnh, định dạng lạ.
Precision của chúng vẫn ~1,000, nên **chúng bỏ sót chứ không báo bừa**. Đừng trích
con số 0,999–1,000 mà không nói nó là trên dữ liệu sinh.

Khi đọc kết quả, lấy bộ viết tay làm mốc; dữ liệu sinh dùng để chặn hồi quy trên
diện rộng, vì nó có 46 274 nhãn so với 553.

Hỏi từng ca một thì **cả nhóm bỏ sót ấy là một cơ chế**, không phải bảy: không có
từ khóa đứng gần thì recognizer không phát ra ứng viên nào, ở bất kỳ điểm nào —
`Số BHXH 0122334455` ra 0,85 còn `0122334455` trơ trọi không ra gì. Nên hạ ngưỡng
không cứu được nhóm này. Tín hiệu cứu được nó là cái tên đứng cạnh: trong 111
mẫu mang nhãn giấy tờ có 61 mẫu kèm một `PERSON`/`PHONE`/`EMAIL`, còn 96 mẫu phủ
định khó cho ra **đúng 0** kết quả thuộc ba nhãn ấy.

Mục 46 của `docs/verification.md` cài tín hiệu ấy, và nó **chỉ dùng được cho hai
trong bảy nhóm**: `PASSPORT` và `OLD_ID_CARD`, nơi hình dạng đã chốt sẵn nhãn.
Với `DATE_OF_BIRTH`, `NATIONAL_ID` và nhóm mười chữ số, số đo bác thẳng — đồng
hiện diện chỉ nói dãy số là *về một người*, không nói nó là *loại giấy tờ nào*,
nên ở đâu nhiều nhãn cùng tranh một hình dạng thì nó đổi một bỏ sót lấy một nhãn
sai. Năm nhóm còn lại vẫn mở.

Mục 45 ghi rằng **ba trong mười ba "báo thừa" và hai trong ba mươi hai "bỏ
sót" của bảng này là lỗi hoặc mâu thuẫn của chính bộ viết tay**, không phải của
tool: hai nhãn `NATIONAL_ID` mã hóa năm sinh 2301, và một số cố định được gắn
nhãn `PHONE` ở một file mà không gắn ở hai file khác. Con số thật do đó cao hơn
bảng này một chút. Bộ dữ liệu không được sửa để lộ ra con số ấy.

### So với mục tiêu thiết kế cho 0.1

| Mục tiêu | Đích | Đo được | |
|---|---|---|---|
| F1 thực thể có cấu trúc | ≥ 0,95 | 1,000 sinh · **0,769–1,000 viết tay** | ⚠️ đạt trên dữ liệu sinh, chưa đạt trên bộ viết tay (`EMAIL`, `HEALTH_INSURANCE`, `DEVICE_ID` và `OLD_ID_CARD` đã đạt tuyệt đối) |
| F1 tên người và địa chỉ | ≥ 0,80 | 0,989 / 0,999 sinh · 0,956 / 0,956 viết tay | ✅ (chưa cần mô hình) |
| Thông lượng, chỉ-luật | ≥ 50 MB/s mỗi nhân | **≈ 34** văn xuôi · 10 dày | ❌ trên M1 Max (2026-12-25); 0.1.0 đạt ≈ 60 |

## Cách tính

**Khớp chặt** đòi trùng cả nhãn lẫn khoảng byte. **Khớp phần** chỉ đòi có giao
nhau. Hai con số được báo riêng, không trộn.

Khoảng cách giữa hai cột nói lên điều gì đó. Trên bộ viết tay, `ADDRESS` có F1
khớp chặt **0,956** nhưng khớp phần **1,000**, và `PERSON` 0,956 so với 0,989 —
nghĩa là engine gần như luôn *tìm thấy* thực thể, chỉ đôi khi lấy biên hơi rộng
hoặc hơi hẹp. Với việc che PII thì sai biên ít nguy hiểm hơn bỏ sót, nên đây là
kiểu sai chấp nhận được.

Các thực thể có cấu trúc thì hai cột **bằng nhau** (ví dụ `DATE_OF_BIRTH` 0,982 ở
cả hai): chúng không sai biên, chúng **không tìm thấy**. Đó là hai kiểu sai khác
nhau và cần hai cách chữa khác nhau.

**Recall là chỉ số chính.** Bỏ sót PII làm lộ dữ liệu; che nhầm chỉ làm mất một
ít tính hữu dụng của văn bản. Vì vậy cổng hồi quy trong CI (`quality.yml`) chỉ
chặn khi **recall** tụt quá 0,01 — precision được phép dao động.

## Dữ liệu

Toàn bộ do `vietpii-gen` sinh ra, với seed cố định. Tên người được
ghép ngẫu nhiên từ các từ điển họ, đệm, tên; một phần âm tiết trong đó rút từ một danh
sách tên công khai của người thật ([`verification.md`](verification.md) mục 84), nhưng
không họ tên đầy đủ nào được chép vào. Bộ sinh tạo ra:

- giá trị **đúng** và **sai** cấu trúc (số định danh có mã tỉnh ngoài dải, năm
  sinh ở tương lai), để đo cả hai chiều;
- nhiễu thực tế: mất dấu, viết tắt, dấu chấm/cách xen kẽ, trộn NFC/NFD, lỗi gõ;
- **mồi nhử**: mã đơn hàng, số tiền, ngày tháng, số hiệu văn bản — những dãy số
  trông như PII nhưng không phải;
- 73 mẫu câu trên 11 tình huống: chat, email, hồ sơ y tế, đơn hàng, hợp đồng,
  CRM, biểu mẫu, log hệ thống, câu nhiều số nhưng không có PII, và số sai cấu
  trúc.

## Hai điểm mù đã được vá

**Bộ sinh từng bốc tên từ chính từ điển recognizer tra.** Nghĩa là mọi mẫu
`PERSON` đều khớp từ điển 100 %, và bộ đo **không thể thấy** trường hợp tên nằm
ngoài từ điển — đúng trường hợp hay gặp nhất trong dữ liệu thật, vì tên người
Việt là tập mở.

Lỗi này có thật: `"Người nhận: Trần Tài"` chỉ được 0,79 và trượt ngưỡng 0,80,
trong khi bộ đo lúc đó vẫn báo recall `PERSON` rất cao. Nay 12,5 % tên dùng âm tiết **cố
ý giữ ngoài từ điển** (`HELD_OUT_GIVENS`), và có test chặn việc ai đó thêm chúng
vào từ điển cho "đầy đủ hơn".

**Phân bố độ dài tên sai 15 lần.** Hai lần tung đồng xu độc lập cho ra 18,8 %
tên hai thành tố, trong khi số liệu thật là 1,2 %. Nay lấy đúng phân bố thật
(2 thành tố 1,2 % · 3 thành tố 82,7 % · 4 thành tố 15,9 %).

Sau cả hai thay đổi, dữ liệu test **khó hơn trước**, nên con số thấp hơn một
chút nhưng đáng tin hơn nhiều.

## Điều phải nói rõ khi trích dẫn những con số này

**Dữ liệu tổng hợp dễ hơn dữ liệu thật.** Bộ sinh tạo ra đúng những biến thể mà
người viết nó nghĩ tới; văn bản thật còn những biến thể chưa ai nghĩ tới. Điểm
trên dữ liệu thật **sẽ thấp hơn**. Con số ở đây dùng để theo dõi hồi quy giữa các
phiên bản, không phải để hứa với người dùng.

Và: **không có điểm số nào ở đây nói rằng hệ thống của bạn tuân thủ pháp luật.**
vietpii là công cụ kỹ thuật.

## So với Presidio

Xem `bench/comparison.md` (script: `bench/compare_presidio.py`).
