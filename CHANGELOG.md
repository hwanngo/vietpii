# Nhật ký thay đổi

> **In English:** this file follows [Keep a Changelog](https://keepachangelog.com)
> and [Semantic Versioning](https://semver.org). Entries are written in
> Vietnamese.

Theo [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) và
[Semantic Versioning](https://semver.org/lang/vi/).

## [Chưa phát hành]

**Ai dùng gói Go hay `redact_jsonl` của Python nên nâng cấp**: 0.1.0 có thể sập sau `Close()` ở Go, và để
nguyên PII mà không báo ở Python. Xem mục Sửa.

### Đổi hành vi

- Bí danh **có khóa** dài 16 ký tự hex thay vì 8, nên khác với bí danh do 0.1.0 cấp. Tám ký tự thì 200.000 số
  điện thoại đã có vài cặp chung nhãn, và khôi phục trả số của người này vào chỗ người kia. `Hash` không đổi.
- `mask` luôn che ít nhất một nửa giá trị: `1985` ra `**85`, trước đây ra nguyên `1985`.
- `is_fully_reversible()` là `false` khi `label` dùng chung một nhãn cho hai giá trị khác nhau.
- Python `redact_jsonl` báo `ValueError` và không ghi gì nếu có dòng thiếu trường chuỗi cần che;
  `strict=False` thì chép nguyên dòng ấy. CLI `redact --jsonl` thoát mã khác 0 trong cùng trường hợp.
- Khóa HMAC rỗng, `keep_last` âm, ngưỡng âm hoặc NaN, và tên tùy chọn wasm gõ sai nay là lỗi.

### Thêm

- Nhận thêm ngày sinh: `Đỗ Sinh, sinh 14/11/2014`, `Nam, 15/12/1994`, `sinh tại Nghệ An ngày …`, ngày đã xa đứng
  sát số hộ chiếu, `Cụ Lê Văn Tư (1945 - 2019)`.
- Báo thừa ít hơn: nhãn biểu mẫu gõ không dấu (`HO VA TEN`, `HO CHIEU`, `MA GD`) không còn là tên người;
  `khóa 2014`, `quyển 2021` và `created_at` đứng sau một ngày sinh không còn là ngày sinh; mã giao dịch, hóa đơn,
  `ref=` cạnh tên ngân hàng không còn là số tài khoản; cột MSSV không còn là hộ chiếu.
- Trang dùng thử trong trình duyệt: <https://hwanngo.github.io/vietpii/demo/>.
- CLI `--key-file`: đọc khóa HMAC từ tệp, để khóa không hiện trong danh sách tiến trình.
- `vietpii-llm`: `last_error()` cho biết lần gọi model gần nhất hỏng vì sao.
- Logo cho dự án, hiện ở README các gói, docs.rs và gói NuGet.
- Nhận ngày sinh không có nhãn khi nó đứng sát sau tên và có thêm bằng chứng: giấy tờ tùy
  thân kề bên, từ chỉ quan hệ gia đình, hoặc danh sách từ ba dòng dưới tiêu đề như
  `Danh sách lớp 6A`.
- Nhận tên gõ thường, và tên mang họ trùng từ thường (`Đồng`, `Quản`, `Lục`), khi đứng sau từ
  dẫn như `khách`, `tài xế`, hoặc ở đầu một ô mà ô kế tiếp là số giấy tờ, số điện thoại, ngày.
- Địa chỉ gồm cả số tầng, số căn, lô, tên tòa nhà và chung cư đứng đầu: `Tầng 13, tòa nhà Hoàng Long,
  242 Trần Hưng Đạo, …`. Số nhà `159bis` cũng thuộc về địa chỉ.
- Địa chỉ không còn nuốt tên người đứng trước (`Huỳnh Bích Hậu, Tổ 14, …`), số lượng đứng sau
  (`… Quảng Trị 540kg`) hay câu kế tiếp, và không còn bị cắt ở `Thủ Dầu Một`, `Từ Sơn`.
- Từ điển tên người có thêm các họ như `Khúc`, `Giáp`, `Khuất`, tên đệm như `Tấn`, `Viết`, `Đại`, và một
  danh sách riêng cho những họ trùng từ thường.
- Nhận ngày sinh hay năm sinh đứng sau tên khi có giới tính hoặc giấy tờ kề bên.
- Nhận mã số thuế cá nhân chỉ ghi `MST`, kể cả trong cột của bảng, khi nó bắt đầu bằng 8, có
  dấu hiệu của một người, và quanh đó không nhắc tới tổ chức nào.
- Nhận tọa độ viết cho người đọc: độ-phút-giây, dấu phẩy thập phân, và cặp số ngăn bằng dấu
  cách, `|`, `/`, `;`.
- Nhận mã BHXH chỉ ghi `mã số` sau tên người, khi phần trên nói về bảo hiểm.
- Nhận thẻ BHYT viết thường hoặc ngắt nhóm khi chỉ có chữ `thẻ` đứng trước.
- `KĐT` (khu đô thị) là phần của địa chỉ.
- Nhận tên có chữ ngoài từ điển, kể cả gõ thường, khi nó đứng sau nhãn chỉ người (`Người bị kiện:`,
  `họ tên bé:`) hoặc ngay trước số giấy tờ. Từ điển họ có thêm các họ Cơ Tu và Cơ Ho.
- Nhận địa chỉ kiểu `ấp Chợ, Long Bình Điền, Chợ Gạo`: thôn xóm hoặc số nhà, rồi ít nhất hai địa danh
  cách nhau bằng dấu phẩy.
- Nhận số tài khoản tách nhóm ba số khi có nhãn đứng sát, biển xe máy viết thường hoặc có hai chữ cái,
  bằng lái đứng trước `hạng B2`, và số hộ chiếu mới đứng cạnh số cũ.
- Nhận năm sinh nằm giữa tên và số giấy tờ (`Lại Văn Thiện; 1953; 3497…`), và mã BHXH, mã số thuế đã
  được gọi tên ở phần trước của câu.
- Nhận họ tên gõ thường ở giữa câu khi mở đầu bằng một họ viết đủ dấu, không trùng từ khác:
  `nội dung 800m nữ, phạm ngọc yến về nhất`.
- Nhận ngày sinh trong ô bảng không có tên cột, trong câu trả lời ngay dưới câu hỏi ngày sinh, và khi nhãn viết
  tắt hoặc gõ nhầm (`nsinh`, `sih năm`, `chào đời`, `tuổi Sửu, 1985`).
- Nhận số CMND, BHXH, bằng lái, tài khoản và mã số thuế dưới các nhãn ngắn hoặc đời thường: `chứng minh`, `BHTN`,
  `bằng B2`, `hoàn tiền về`, `IBFT`, `giảm trừ … mst`.
- Nhận họ tên gõ thường từ ba chữ sau một từ chỉ người (`cử tri hoàng thế tân`), và tên nữ Ê Đê viết không
  nháy (`H Wen Ayŭn`).
- Nhận tên gõ không dấu nằm trong câu có dấu (`hôm qua khách tran my linh có tới`), và tên đứng sau
  `Người lập biên bản:`, `tiếp nhận Nữ`, `lớp trưởng`, `cô dâu`.
- Nhận tên chiếm trọn một mục danh sách hay ô bảng (`- Văn Đức Khánh: 2 thùng bia`), tên họ `Công Tằng Tôn Nữ`,
  tên sau `ts.`, `bác tài`, `nhà cô`, và tên trong câu viết hoa toàn bộ.
- Nhận ngày sinh viết chữ ngay sau tên (`Trần Văn Lộc 12 tháng 4 năm 1988 hộ chiếu …`), ở dòng dưới tên, và
  dưới các nhãn `D.O.B`, `s/n`, `mẹ em 1962`.
- Nhận mã số thuế có chữ nói là của một người (`mst em …`, `… là mst của tôi`) hoặc trong thẻ `<Buyer>` của hóa
  đơn, mã BHXH sau `chốt sổ`, `VssID`, số đính chính sau `phải là`, và số hộ chiếu viết cách `Q 1787166`.
- Nhận mã số thuế, mã BHXH, số bằng lái và số tài khoản khi nhãn đứng xa, có khi ở câu trước (`cái mã thuế em bảo
  chị tra ấy, đây: 8…`), nhờ chủ đề của đoạn văn; và số tài khoản VietinBank kiểu `711A…`.
- Nhận ngày sinh đọc bằng chữ (`sinh ngày hai mươi ba tháng bảy năm …`), `bé sinh năm 2k18`, `chào đời … ngày …`,
  và tên nữ gõ không dấu có `thi` (`toi ten giap thi ngoc ly`).
- Nhận tên nhờ các mục bên cạnh: trong một danh sách hay bảng mà phần lớn mục đã là tên người, mục còn lại viết
  cùng kiểu cũng là tên (`3. thổ đại hậu - 06/12/2007`). Nhận cả tên đứng ngay trước `sinh ngày …`, và tên gõ
  không dấu sau lời xưng (`em trai ten dang khoi vi`).
- Nhận ngày sinh khi cả đoạn đang nói về khai sinh hay tuổi (`giấy ghi 09/06/2010`), năm sinh của từng người trong
  nhà (`Bố: 1960. Mẹ: 1963.`), tháng và năm (`sinh tháng 5/2015`), sinh nhật chỉ có ngày và tháng
  (`04/3 là sinh nhật vợ em`), và các cách viết `sinh mồng 3 tháng 2`, `sinh khoảng năm 1945`, `đẻ … ngày`.
- Nhận địa chỉ kiểu `Lô C38, khu dân cư Tân Tiến, …`, `K44/37 Lê Lợi, Sầm Sơn`, và địa chỉ gõ thường mở đầu bằng
  `thôn`, `xóm`, `ấp`.

### Sửa

- **Vá rò: hai kết quả chồng nhau một phần** không còn làm mất hẳn một bên. `SĐT 0912 345 678 đường Lê Lợi,
  phường Bến Nghé, quận 1` từng chỉ che số điện thoại. Nhờ vậy LLM cũng không còn gỡ được thứ luật đã tìm ra.
- **Vá rò: Python `redact_jsonl`** từng bỏ qua `{"type":"text","text":"…"}`, khóa lặp và khóa lồng, và làm hỏng
  emoji viết dạng `\ud83d\ude00`.
- **Vá rò: Ruby** từng trả nguyên văn chuỗi không phải UTF-8.
- **Go không còn sập** sau `Close()`: bộ nhớ từng bị giải phóng lần thứ hai khi GC chạy. `Close` gọi song song
  với lệnh khác cũng an toàn.
- **Không còn sập** khi giải `%XX` có chữ tiếng Việt, khi có ký tự U+2028 giữa dấu `+` và số điện thoại, và khi
  `redact_findings` nhận kết quả của một văn bản khác.
- **Một từ lặp lại trên cùng một dòng** không còn làm thời gian tăng theo bình phương độ dài: 80 KB chữ `Hoa ` từ
  2,8 s xuống 0,02 s. `analyze` của Ruby cũng vậy.
- Văn bản gõ tách dấu (NFD) cho kết quả y như gõ dựng sẵn; trước đây `Hà` và `Hạ` chung một bí danh.
- Số hộ chiếu đứng ngay sau địa chỉ, và số điện thoại nằm trong email khi tắt loại EMAIL, không còn lộ.
- NER đọc hết văn bản thay vì 256 token đầu, và hiểu nhãn không tiền tố (`NATIONAL_ID`), `S-`, `U-`.
- `vietpii-llm` thử mọi địa chỉ của `localhost`, và không còn chờ hết hạn khi server giữ kết nối.
- CLI: tệp `--mapping` chỉ chủ tệp đọc được, và vẫn được ghi khi một dòng JSONL hỏng.
- Go và Ruby không còn in khóa HMAC ra log. Java không còn để lại thư viện trong thư mục tạm (trừ Windows).
- Đầu số `0259` là Ninh Thuận, không phải Gia Lai; thêm ký hiệu biển số `39` (Đồng Nai).
- Các gói Go, Java, .NET và npm có tệp giấy phép.
- Tài liệu nói rõ từ điển tên có dùng âm tiết rút từ một danh sách tên thật công khai.
- Tên viết hoa toàn bộ không còn kéo theo chữ của câu (`TRẦN GIA HUY ĐÃ THANH TOÁN`).
- Không còn nhận nhầm tiêu đề và nhãn (`DANH SÁCH LỚP`, `Ma OTP`, `Chánh Văn phòng`), tên trường đại học,
  tiểu học, tượng đài và danh sách tuyến đường thành tên người.
- Không còn nhận nhầm tỉ số bóng đá, giờ tàu và câu `34 tỉnh, thành phố` thành địa chỉ, ngày hết hạn và năm
  học thành ngày sinh, cốt thép `phi 17a139` thành biển số xe.
- `KĐT Văn Khê, La Khê, Hà Đông` không còn bị nhận là tên người.
- Địa chỉ IP đứng ngay trước địa chỉ MAC không còn bị bỏ sót.
- Số căn hộ đứng trước `toà`, `tầng` (`P1204 toà CT2 …`) không còn lộ ra ngoài địa chỉ.
- Từ ghép viết hoa có chữ đầu trùng một cái họ (`LÝ DO`, `NÔNG NGHIỆP`, `DƯƠNG TÍNH`) không còn là tên người.
- Số tiền như `7.240.000.000` không còn bị nhận là địa chỉ IP.
- `sổ BHXH số 7967889482 đóng tại …` không còn bị bỏ sót vì `đóng` bị đọc thành `đồng`.
- `mst: …` đứng gần nhãn tài khoản hay BHXH không còn mang nhãn của trường kia.
- Tên gõ không dấu không còn kéo theo động từ đứng sau (`nguyen van hung co toi`).
- Quốc hiệu viết hoa không dấu (`CONG HOA XA HOI CHU NGHIA VIET NAM`) và `LÝ LỊCH TRÍCH NGANG` không còn bị nhận
  là tên người.
- Số tổng đài `1900…`, `1800…` cạnh tên ngân hàng không còn bị nhận là số tài khoản.

### Hiệu năng

- Chậm hơn 0.1.0 khoảng 1,8 lần vì xét nhiều luật hơn: ≈ 34 MB/s một nhân trên văn xuôi (0.1.0: ≈ 60).
- Tra từ điển tên, so chữ có dấu và đọc ngày tháng không còn cấp phát hay làm lại nhiều lần: danh sách nhanh
  hơn khoảng 32%, bảng khoảng 20% dù đã thêm các luật nhận tên và ngày sinh ở trên.
- Câu đầu tiên của mỗi tiến trình nhanh hơn khoảng 2,5 lần (5 → 2 ms): dòng lệnh và hàm serverless chỉ đọc vài
  câu không còn phải dựng những bảng mà chúng không dùng tới.

## [0.1.0] - 2026-12-22

Bản ổn định đầu tiên. **Ai đang dùng rc.5 nên nâng cấp**: rc.5 để lọt hoàn toàn `+84 912345678`
và `028 38124477`, và một con số đứng cạnh có thể làm lọt cả số điện thoại.

### Đổi hành vi so với rc.5

- Tỉnh hay thành phố đứng một mình, và `UBND tỉnh …`, không còn là ADDRESS.
- Tên người nước ngoài (`O'Connor`) không còn được che, trừ khi gắn `NerEngine`.
- Bí danh **có khóa** của tên và địa chỉ có dấu đổi giá trị. `Hash` không đổi.
- Số từ 9 chữ số đã nhận ra thì được che ở mọi lần lặp lại.
- CLI `redact --jsonl` thoát mã 1 khi không dòng nào có trường `--field`.

### Thêm

- **Đọc dòng tiêu đề của CSV, CSV dấu chấm phẩy và TSV.** Trước đây ngày sinh,
  số tài khoản, GPLX và mã BHXH trong một tệp CSV gần như mất sạch.
- **Nhãn dán liền giá trị**: `sđt0912345678`, `cccd079185001234`.
- **Tên trường viết ghép**: `ngaySinh`, `soTaiKhoan`, `stk_nhan`, `account_number`.
- **Ngày sinh viết bằng chữ** (`15 tháng 3 năm 1985`, trước chỉ che mỗi năm), năm
  hai chữ số, có dấu cách, viết liền, và ISO kèm giờ.
- Số điện thoại viết giãn (`0912 - 345 - 678`), hộ chiếu viết thường có nhãn.
- **Tên người gõ thường**, khi có nhãn hoặc `thị`/`văn` thế chỗ chữ hoa:
  `em tên là lê thị thu nguyệt`.
- **Biển xe máy viết như in trên biển**: `29-B1 123.45`.
- **Bớt báo thừa trên văn xuôi**: ISBN không còn là số điện thoại, `Hoa Kỳ` không
  còn là tên người, `địa bàn`/`cơ bản`/`nhà xuất bản` không còn mở đầu một địa chỉ,
  dấu thời gian đầu dòng log không còn là số tài khoản.
- **Nhanh hơn 12–15%** nhờ dựng bảng từ khóa thành DFA; khởi động chậm thêm khoảng 1 ms.
- `Phó Bí thư`, `Đại học Y Dược`, `sông Hoàng Hà`, `Nguyên Đán` không còn là tên người.
  Các bảng loại trừ so có dấu, nên `Đỗ Thái`, `Lương Thắng`, `Nguyễn Văn Giúp` vẫn là người.
- Tên ký cuối thư (`Em cảm ơn, Ngọc Mai`), tên sau `Trưởng thôn`, và hộ chiếu tám chữ số có
  nhãn nay được che; `tuyến Hà Nội - Lào Cai` không còn là địa chỉ.
- **Vá rò: họ `Chu`, `Ma`, `Châu` không còn bị cắt khỏi tên** (`Chu Hà Khôi`), và số điện
  thoại sau người tên `Công Tý` không còn bị đọc thành mã số thuế.
- **Vá rò: địa chỉ đứng ngay sau tên** kết thúc bằng `Lộ`, `Tổ`, `Đường`, `Ý` (`Trần Thị Lộ,
  12 Lê Lợi, phường 5`) không còn mất cả số nhà lẫn tên đường.
- **Vá rò: ký tự ẩn, chữ số fullwidth và chữ `O` thay số `0`** không còn che được giá
  trị khỏi bộ nhận dạng, ở mọi loại.
- Nhận thêm nhãn `mst_ca_nhan`, `maBHXH`, `HC`, `NS 15/03/1985`, và ngày sinh viết
  `15-Mar-1985`.
- **Vá rò: họ Chu, họ Ma** (`Chu Song Tuyền`, `Ma Thanh Đạt`) không còn bị cắt khỏi
  tên như xưng hô `chú`, `má`.
- IMEI có nhãn vẫn được nhận khi sai số kiểm tra.
- **Vá rò: số nhà và tên đường gõ thường** (`12 lê lợi, quận 1`) nay nằm trong
  ADDRESS. Trước đây chỉ `quận 1` được che.
- `Tỉnh ủy Cà Mau`, `tôn vinh vẻ đẹp tinh tế`, `năm 1975, huyện …` và danh sách tên
  tỉnh không còn ra ADDRESS sai; khoảng năm và ngày gần tên ngân hàng không còn là số
  tài khoản.
- **Số lặp lại**: một số (từ 9 chữ số) đã nhận ra thì mọi lần lặp lại của nó trong cùng
  văn bản cũng được che, kể cả khi lần sau không có nhãn.
- Tên hành khách trên vé máy bay (`NGUYEN/THI HONG VAN`); tài khoản nhận trong nội dung
  chuyển khoản do ngân hàng ghi.
- **Địa chỉ gõ không dấu có chữ `duong`** (`12 duong nguyen trai, quan 1`), trước đây bị bỏ
  sót hoặc nhầm thành tên người. Số dính nhãn cả hai phía (`sđt…zalo…`, `stk…vcb`).
- **Quê quán và nơi thường trú trên thẻ căn cước** được che từ cấp đầu tiên, kể cả khi giá
  trị nằm ở dòng dưới nhãn. Bảng căn cột bằng dấu cách cũng đọc tên cột.
- **JSON đã thoát ký tự** (`\n`, `\u1ed3`) được đọc như văn bản thường; trước đây gần như mọi
  giá trị sau `\n` đều lộ.
- **`INSERT INTO … VALUES`, bảng HTML, bảng psql và mysql**: tên cột áp cho mọi hàng.
- Tệp viết liền một dòng không còn chạy lâu theo bình phương độ dài.
- **Tệp CSV chỉ có một cột nhạy cảm** (`id,ngaySinh,status`) nay được che ở mọi hàng, không
  chỉ hai ba hàng đầu. CMND, hộ chiếu, biển số, thẻ BHYT, IMEI cũng đọc tên cột.
- Tên viết theo cả hai lối bỏ dấu (`Thùy` và `Thuỳ`); tên dừng trước `CK`, `CHUYEN TIEN`,
  `BKS`; năm sinh dạng `(SN 1956)`; địa chỉ `hẻm 48 Trần Kế Xương`, `… P5 Bình Thạnh`,
  `285 Cách Mạng Tháng 8, P.12`. Từ điển tên gọi thêm khoảng 120 âm tiết thông dụng.
- `L’Oréal`, `People’s Choice`, `La Défense`, `Thai Airways` không còn là tên người;
  `UBND tỉnh Đồng Nai` không còn là địa chỉ. **Đổi hành vi:** tên người nước ngoài như
  `O'Connor` vì thế cũng không còn được che.
- **Địa chỉ dừng đúng chỗ câu văn đi tiếp**: `tỉnh Bình Định đã yêu cầu các` không
  còn nằm trong span.
- **Đổi hành vi:** cả một tỉnh hay thành phố đứng một mình (`tỉnh Cà Mau`) không còn
  là ADDRESS khi không có nhãn địa chỉ. Từ cấp quận trở xuống vẫn nhận như cũ.
- `VCB`, `TCB`, `ck vào` là nhãn số tài khoản; email có dấu cách cạnh `@` với các
  hộp thư phổ biến.

### Sửa

- **Nhanh hơn khoảng 17%** trên văn xuôi (≈ 60 MB/s một nhân) và 13% trên văn bản dày PII,
  kết quả không đổi.
- **Bí danh không còn gộp hai người khác dấu.** `Nguyễn Văn Hùng và Nguyễn Văn Hưng` từng
  thành `<PERSON_1> và <PERSON_1>`, và khôi phục trả tên người này vào chỗ người kia.
  **Bí danh có khóa của tên và địa chỉ có dấu vì thế đổi giá trị** so với rc.5; `Hash`
  không đổi.
- **Danh sách cho phép không còn thả nhầm người khác dấu**: cho phép `Nguyễn Văn Hùng` từng
  thả luôn `Nguyễn Văn Hưng`. Khai không dấu thì vẫn khớp mọi cách bỏ dấu.
- Số điện thoại trong danh sách cho phép khớp mọi cách viết (`0912 345 678`, `+84912345678`),
  và địa chỉ được phép không còn bị che lẻ từng mảnh.
- **`vietpii.langchain.Anonymizer`: hai người ở hai lượt gọi không còn chung `<PERSON_1>`**,
  nên câu trả lời không còn mang tên của người ở lượt trước. `deanonymize` nhận cả tin nhắn
  của model chat.
- **CLI: khôi phục tệp `--jsonl` không còn trả nhầm người.** Mọi dòng từng nhận tên và số
  điện thoại của dòng đầu.
- **CLI: `--jsonl` báo khi có dòng không được che** vì thiếu trường `--field`, và thất bại
  khi không dòng nào có (gõ sai tên trường). Phần còn lại của dòng nay giữ nguyên từng byte;
  trước đây số lớn bị làm tròn và khóa bị xếp lại.
- CLI: bảng của `analyze` trên tệp 1,3 MB in trong 0,1 s thay vì 6,5 s.
- `vietpii-llm`: tên ngắn do model trả về (`An`) không còn khớp vào giữa `Anh`, `Lang`.
- Văn bản vốn có sẵn chữ `<PERSON_1>` không còn bị chèn tên người khác khi khôi phục.
- `restore` chạy theo độ dài thay vì bình phương, và luôn trả cách viết gặp đầu tiên.
- Số nhà sau từ chỉ nơi chốn được che cùng tên đường (`ra số 7 Trần Cao Vân`); trước đây chỉ
  tên đường được che, dưới nhãn PERSON. Tên đường ở giao lộ không còn là tên người.
- Ngày mất trong cáo phó không còn bị gọi là ngày sinh; tên trường (`THCS`, `THPT`) và phần
  số của mã hàng, mã hợp đồng không còn bị báo nhầm.
- Số nhà nhiều tầng viết thường (`45/3/12 bùi quang là, p12`) được che trọn.
- **Văn bản dài viết liền một dòng** không còn chậm theo bình phương: 1 MB có chữ `MoMo`
  từng mất gần 8 giây, nay dưới 0,1 giây.
- **Nhãn đứng sát dấu nháy cong, gạch đầu dòng hay emoji không còn mất**:
  `“STK”: …`, `•STK …`. Mọi ký tự ngoài ASCII từng bị coi là chữ cái.
- Gạch ngang Unicode và dấu cách hẹp ngăn được nhóm chữ số: `0912–345–678`.
- Tiêu đề của bảng gạch đứng với tới mọi hàng, không dừng ở hàng 24.
- Ngày cấp đứng sau ngày sinh trên cùng dòng không còn bị nhận là ngày sinh.
- **Hai giá trị cạnh nhau không còn làm hỏng nhau**: nhãn BHXH, STK, MST, GPLX không lan sang
  số kế bên; địa chỉ không nuốt ngày sinh, nhãn hay họ tên ở trường kế; hai tên cách nhau
  bằng tab không còn mất cả hai.
- **Số điện thoại viết giãn có con số theo sau không còn lọt**: `SĐT 0912 345 678 2 cái áo`,
  `0912 345 678 0987 654 321`. CCCD, IP và ngày tháng cũng vậy.
- **`+84 912345678` và `028 38124477` nay được che**; trước đây lọt hoàn toàn, kể cả có nhãn.
- **Số tiền, giờ, ngày đứng sau không còn làm lọt con số trước nó**: `0912345678 500.000`,
  `CCCD 079185 004418 9h30`, `STK 1903 6612 3400 11 5 triệu`.
- **Con số ngắn đứng cạnh không còn làm lọt năm sinh, biển số, IP, tọa độ**:
  `sinh năm 1985 25 tuổi`, `2 59A-123.45`.
- Nhận `sinh ngày 15 03 1985` và `hộ chiếu C 1234567` khi có nhãn đứng sát.
- **Bớt che nhầm bảng số liệu**: một hàng số tình cờ qua được Luhn không còn là số thẻ hay IMEI.
- Biển số trong tên tệp (`anh_59A-123.45_truoc.jpg`) được che trọn.
- Số điện thoại viết giãn ngay sau biển số (`BKS 21M-78965 0596 397 722`) được che.
- Tọa độ viết `vĩ độ 15.8472 kinh độ 109.6315` hay `12.71264N, 108.07739E`, và biển rơ-moóc
  `12R-004.71`, được nhận.

## [0.1.0-rc.5]

Hai chuyện, và chuyện thứ hai mới là chuyện chính: **một thực thể mới** và
**thông lượng gần gấp đôi**, rồi **sáu bản vá độ chính xác** đọc từ chính những
ca sai của bộ viết tay.

Trên bộ viết tay, micro F1 đi từ 0,936 lên **0,948**, recall 0,913 → **0,935**,
macro F1 0,908 → **0,936**. Micro precision nhích 0,960 → **0,961**, và
`01-hard-negatives.txt` — 96 dòng không chứa PII nào — vẫn **1,000**. Dữ liệu
sinh đứng nguyên 0,976, đúng như mọi bản trước: bộ sinh dùng chính từ điển của bộ
nhận, nên nó không thấy được thứ bộ viết tay thấy.

Thông lượng một nhân 27,7 → **≈ 50 MB/s** trên văn xuôi mật độ PII thực tế. Đọc
con số ấy cho đúng: đó là **sát vạch** mục tiêu thiết kế 50 MB/s, không phải
vượt — ba lần chạy cho 49,92–50,13 MB/s, tức bộ đo không phân biệt được "vừa
đạt" với "vừa hụt".

Và một phần của bản này là thứ **không** có trong mã: mục 45 và 46 của
`docs/verification.md` ghi lại năm thí nghiệm được cài thật, đo thật rồi gỡ bỏ,
cùng năm ca "sai" trên bảng điểm là lỗi của chính bộ dữ liệu chứ không phải của
tool. Bộ dữ liệu không được sửa để lộ ra con số đẹp hơn.

### Thêm

- **Dấu hiệu đồng hiện diện cho hộ chiếu và CMND 9 số.** Hai thực thể này không
  có cấu trúc nào tự kiểm được, nên recognizer bắt buộc phải thấy từ khóa
  (`CMND`, `hộ chiếu`) mới báo — và cổng ấy đánh rơi trọn những bản ghi viết theo
  lối liệt kê, nơi không có nhãn nào cả: `Bùi Quang Thản → 183774521 →
  0345112334`. Vắng từ khóa, recognizer nay vẫn phát ra một **ứng viên dưới
  ngưỡng** (0,25), rồi một lượt hậu kỳ cộng 0,18 nếu **cùng dòng** có một
  `PERSON`, `PHONE` hay `EMAIL` đã tự qua vạch — thành 0,43, qua ngưỡng nhưng
  thấp hơn hẳn cùng dãy số khi có từ khóa. Neo phải tự qua vạch, không được chồng
  lên chính ứng viên, và phải cùng dòng. Bộ viết tay: `OLD_ID_CARD` F1 0,769 →
  **1,000**, `PASSPORT` 0,875 → **0,941**, micro 0,944 → **0,948**, macro F1
  0,919 → **0,936**, macro recall 0,881 → **0,910**. **Micro precision không rơi
  một phần nghìn nào trên cả hai bộ**, và bộ sinh 20 000 mẫu khớp baseline từng
  chữ số. Thông lượng văn bản dày đặc PII 15,8 → 15,6 MB/s (−1,2%), văn xuôi thực
  tế không đổi; đỉnh bộ nhớ 41,4× → 41,3×.

  Ba lần nới rộng đều **bị số đo bác** và đã gỡ: `DATE_OF_BIRTH` (bộ sinh
  precision 1,000 → 0,345, vì nó rải ngày chứng từ trong cùng dải năm với ngày
  sinh), `NATIONAL_ID` (bộ sinh 1,000 → 0,732), và nhóm mười chữ số
  `PERSONAL_TAX_ID`/`SOCIAL_INSURANCE`/`BANK_ACCOUNT` (recall gần như không lên,
  precision rơi tới 0,379). Lý do chung: đồng hiện diện chỉ nói dãy số là **về một
  người**, không nói nó là **loại giấy tờ nào**. Xem mục 46 của
  `docs/verification.md`.

- Thực thể **`GEO_LOCATION`**: cặp vĩ độ/kinh độ, che sẵn. Điều 4 NĐ
  356/2025/NĐ-CP gọi tên *"vị trí của cá nhân được xác định qua dịch vụ định vị"*
  là dữ liệu cá nhân **nhạy cảm**, mà thư viện trước đây không nhận một dạng toạ
  độ nào. Bằng chứng chính là **khoảng giá trị**: vĩ độ (6,5–23,5) và kinh độ
  (102–118) của Việt Nam rời nhau, nên một cặp rơi đúng vào chúng tự nó là đủ, và
  thứ tự `lat,lon` hay `lon,lat` (GeoJSON) tự phân biệt được. Ngoài khung Việt Nam
  thì cần từ khóa. Nhận `10.762622, 106.660172`, `{"lat":…,"lon":…}`,
  `lat=… lon=…`, `geo:…`, `latitude: …, longitude: …`. Không nhận số tiền viết
  theo lối Việt (`10.762.622, 106.660.172`), số phiên bản, hay hai số chỉ cách
  nhau một khoảng trắng. Một cặp cho **hai** kết quả, mỗi con số một span, để che
  xong vẫn còn khóa `"lon"`. Trên bộ sinh: P 1,000 · R 1,000 · F1 1,000; bộ viết
  tay không có ca toạ độ nào nên các chỉ số khác **không đổi**. Thông lượng
  `analyze` giảm chừng 1–2%. Số thực thể: 19 → **20**, bộ che mặc định 17 → **18**.
  Xem mục 40 của `docs/verification.md`.

### Đổi

- **Gộp các lượt quét: thông lượng một nhân 27,7 → ≈ 50 MB/s** trên văn xuôi mật
  độ PII thực tế (+80%), 12,7 → 15,8 MB/s trên văn bản dày đặc PII (+25%; mục
  đồng hiện diện ở trên sau đó lấy lại 1,2%, còn 15,6).
  `redact` + bí danh 11,0 → 13,1 MB/s. Đó là **sát vạch** mục tiêu thiết kế 50
  MB/s, không phải vượt: hai lần chạy cho 49,92–50,03 MB/s. **Độ chính xác không đổi
  một chữ số nào** ở cả hai bộ đánh giá, và test tỷ lệ vẫn tuyến tính. Bốn việc,
  theo thứ tự mức lãi:
  - Cờ `capitalized` / `all_caps` của token nay hỏi hoa/thường trên **dạng cơ sở**
    đã bỏ dấu, chứ không trên ký tự còn dấu: với ASCII đó là hai phép so sánh, với
    `ễ` là một phép tìm bảng Unicode, mà ba phần mười ký tự văn xuôi Việt mang
    dấu. −14,9 ms trên 2 MB, tức 20% toàn bộ thời gian.
  - `ipv6_addresses` mọc ứng viên từ dấu **hai chấm** thay vì phân loại từng byte
    của cả văn bản — `a`–`f` vừa là hex vừa là chữ cái thường gặp, nên lượt cũ
    dựng ứng viên ở gần như mọi từ rồi vứt đi. 7,9 → 0,16 ms.
  - `pattern.rs` duyệt danh sách token **một lượt** thay vì năm (mỗi mẫu một
    lượt, 26 MB mỗi lượt), và câu hỏi "văn bản có bị máy làm hỏng chữ hoa không"
    nay trả lời một lần cho cả văn bản thay vì dò lại một cửa sổ token cho mỗi
    chữ hoa đầu câu.
  - Chuẩn hóa và tách token thành **một** lượt, vì cả hai duyệt đúng một dãy ký
    tự. Tự nó phép gộp này gần như không lãi gì; cái nó làm là **phơi ra** chi
    phí hoa/thường ở gạch đầu dòng đầu. Xem mục 44 của `docs/verification.md`.

  Hai thay đổi hành vi nhỏ, cả hai theo chiều đúng hơn và đều có test canh:
  `nh<U+00AD>UNG` nay vẫn bị nhận là hỏng chữ hoa (ký tự không hiện hình không
  che được dấu vết, đúng luật mà `is_invisible` vốn theo), và ở chế độ
  `decode_percent_encoding` thì cờ viết hoa đọc ký tự **đã giải mã** chứ không
  đọc chuỗi escape — `%54%68%69` là "Thi", và nói nó không viết hoa thì sai.

- Đỉnh bộ nhớ đo lại: **41,4 lần** kích thước đầu vào trên văn bản dày PII (bản
  ghi trước 40,5×, phần lớn phần chênh là ngữ liệu đã đổi). Biên token của lượt
  gộp được thả ngay sau khi dựng xong danh sách token; để nó sống hết lần gọi thì
  đỉnh lên 45,4×. Bộ đo bộ nhớ nay **ở lại trong kho** (`tests/memory.rs`,
  `#[ignore]`): trước đây nó là một đoạn dùng-một-lần rồi xoá đi, nên con số 40×
  trong tài liệu là một lời khẳng định không ai kiểm lại được.

### Sửa

- **Địa chỉ MAC lối Cisco** (`3c5a.b411.2233`, ba nhóm bốn hex) nay được nhận.
  Trước đây bị từ chối hẳn, với ghi chú rằng nó "trùng hình dạng với nhiều mã nội
  bộ khác" — đếm lại trên cả `eval/external` lẫn 20 000 mẫu sinh thì hình dạng
  `[4].[4].[4]` xuất hiện **đúng hai lần**, cả hai đều là MAC thật, không một ca
  trùng nào. Điểm nền 0,50, thấp hơn 0,65 của lối `aa:bb:cc:dd:ee:ff` vì bằng
  chứng hình dạng yếu hơn, nhưng vẫn tự trên ngưỡng: cổng từ khóa sẽ bỏ sót cả
  hai ca, vì bảng `DeviceId` không có `mac` trần (bỏ dấu xong trùng `mắc`) hay
  `thiet bi` trần. Bộ sinh nay cũng viết một phần năm số MAC theo lối này, nên
  con số chất lượng mới tính cả nó — việc ấy làm luồng RNG của `--seed 42` dịch,
  nên mọi số nhãn vàng đổi (47 003 → 46 562) và PERSON F1 0,959 → 0,957 là **mẫu
  khác**, không phải hồi quy. Bộ viết tay: DEVICE_ID recall 0,750 → **0,875**, F1
  0,857 → **0,933**, precision giữ 1,000, micro 0,942 → **0,944**. Thông lượng
  không đổi. Xem mục 43 của `docs/verification.md`.

- **Từ khoá địa chỉ nay xét dấu**, nên một chữ thường không còn xoá mất cái tên
  đứng sau nó. `address_cues.txt` chỉ có dạng bỏ dấu, nên `tờ` (trong "giấy tờ")
  trùng `tổ`, `bạn`/`bàn` trùng `bản`, `tình` trùng `tỉnh` — mà
  `preceded_by_address_cue` là cổng loại trừ **cứng**, nên "Hồ sơ gồm giấy tờ
  Nguyễn Văn An", "Bạn Trần Thị Mai Khuyên", "Bàn Sùng Thị Máy" đều mất tên hoàn
  toàn. Tệp từ khoá nay viết **có dấu** và được bỏ dấu lúc nạp, khớp trên bản bỏ
  dấu rồi xác nhận lại bằng dấu — đúng nếp `admin_units.csv` và `surnames.txt`
  vẫn dùng, với `accent_confidence` vốn đã có test từ trước. Văn bản gõ không dấu
  giữ nguyên hành vi cũ là chặn, vì ở đó không có dấu nào để phân biệt. Bộ viết
  tay: PERSON recall 0,945 → **0,950**, F1 0,945 → **0,948**, micro 0,941 →
  **0,942**, precision không đổi; bộ sinh không đổi một phần nghìn nào — nó viết
  địa chỉ bằng đúng tín hiệu có dấu nên **về cấu trúc không thấy được** lỗi này.
  Giá: `analyze` mất chừng 1% thông lượng. Xem mục 42 của `docs/verification.md`.

- Ký tự không hiện hình không còn cắt một con số làm đôi. Dấu nối mềm `U+00AD`
  (Word chèn khi ngắt dòng) hay khoảng trắng rộng-không `U+200B` (dán từ web) lọt
  vào giữa `0912345678` làm dãy vỡ thành hai nhóm ngắn và **số biến mất hẳn** —
  mà bản đã che nhìn bằng mắt thì giống hệt bản gốc, nên lỗi này lặng lẽ. Nay
  `strip_char` bỏ hẳn chúng và `digit_runs` đi xuyên qua chúng mà không đóng nhóm.
  Span vẫn bao trọn, nên che không sót byte. Cũng trong đợt này, `strip_char` gộp
  mọi ký tự có dạng tương thích về đúng một ký tự ASCII (`０`→`0`, `＠`→`@`) cho
  đường chữ và từ khóa; đường số thì chưa, có chủ ý. Một lối tắt ASCII thêm vào
  `strip_char` làm `fold` nhanh thêm 18,4% và `normalize` 12,7%. Xem mục 39 của
  `docs/verification.md`.

- `Operator` không còn in khóa HMAC ra log. Bản `derive(Debug)` in thẳng từng
  byte của khóa, nên một dòng `tracing::debug!(?config)` là đủ để khóa nằm trong
  log — mà khóa ấy là thứ duy nhất ngăn người đọc log dò ngược `<PHONE:3f9a1c>`
  về số thật. `Debug` nay viết tay, chỉ in độ dài khóa.

- `ipv4 192.168.1.1` không còn mất địa chỉ. Chữ số `4` của chữ `ipv4` bị
  `digit_runs` gộp với địa chỉ phía sau thành một dãy năm nhóm, mà bộ nhận IP đòi
  đúng bốn nhóm, nên **cả địa chỉ biến mất** (`ipv6` cũng vậy). Nay chữ số dính
  chữ cái ở đầu dãy không nối với số kế tiếp qua dấu ngăn; dãy dính chữ đứng một
  mình thì không đổi, nên mã BHYT, hộ chiếu và biển số vẫn nguyên. Lỗi có từ
  trước, lộ ra khi quét thử từng mục của bảng từ khóa. Xem mục 38 của
  `docs/verification.md`.

- Tên người viết hoa toàn bộ không còn bị mất khi đứng sau một từ tình cờ trùng
  một tên gọi có thật. `TÀI XẾ TÊN ĐOÀN MINH KHOÁT` trước đây ra **rỗng**: chữ hoa
  toàn bộ xoá mất ranh giới hoa-thường vốn làm vỡ dãy token, nên vòng cắt từ dẫn
  dừng ngay ở `TÀI` và `XẾ` không bao giờ được xét. Nay khi một dãy toàn chữ hoa
  chưa mở đầu bằng một họ, điểm bắt đầu được dời tới token họ đầu tiên mà cả đoạn
  còn lại đều có trong từ điển tên. Trên bộ viết tay: `PERSON` F1 0,942 →
  **0,945**, precision 0,944 → **0,945**, micro F1 0,940 → **0,941**. Tên dân tộc
  thiểu số không bị đụng tới. Xem mục 37 của `docs/verification.md`.

- Bảng từ khóa nhận thêm khóa tiếng Anh của dữ liệu có cấu trúc:
  `{"license":"790123456789"}` và `{"acc":"19036886612013"}` trước đây không nhận
  ra, vì bảng chỉ có nhãn tiếng Việt trong khi JSON và log đặt khóa bằng tiếng
  Anh. Trên bộ viết tay: `DRIVER_LICENSE` F1 0,880 → **0,923**, `BANK_ACCOUNT`
  F1 0,872 → **0,900**, micro F1 0,938 → **0,940**, precision không đổi. Trọng số
  0,40, nhẹ hơn nhãn tiếng Việt, vì `account` và `license` trong văn bản phần mềm
  còn nghĩa khác. Xem mục 36 của `docs/verification.md`.

- `digit_runs` không còn gộp hai số cạnh nhau thành một dãy khi một trong hai
  nhóm đủ dài để tự nó là một số hoàn chỉnh (từ 8 chữ số, đúng cổng dưới của số
  tài khoản). Trước đó `0912345678 15/03/1985` ra **rỗng** — mười số cộng hai số
  bằng mười hai, đúng độ dài định danh, nên dấu cách bị đọc thành dấu ngăn và cả
  số điện thoại lẫn ngày sinh cùng mất. Cùng cơ chế phá `02/09/2001 023456789`
  (ngày sinh + CMND) và `51H-123.45 790123456789` (biển số + GPLX). Trên bộ viết
  tay: `PHONE` F1 0,970 → **0,976**, micro recall 0,915 → **0,917**. Ngoại lệ duy
  nhất là hình dạng `[10, 3]` của MST đơn vị trực thuộc. Xem mục 35 của
  `docs/verification.md`.

- Từ khóa ngữ cảnh nhiều chữ nay khớp cả khi nhãn viết dính bằng gạch dưới:
  `ngay_sinh=`, `so_so_bhxh=`, `so_dien_thoai=`. Trước đó chỉ bản viết cách mới
  khớp, nên trong query string, khóa JSON và tên cột log — ba nơi PII rò rỉ
  nhiều nhất — các thực thể **bắt buộc** có từ khóa (`DATE_OF_BIRTH`,
  `SOCIAL_INSURANCE`, `OLD_ID_CARD`) biến mất hẳn, còn `PHONE` và `NATIONAL_ID`
  mất boost. Trên bộ viết tay: `DATE_OF_BIRTH` F1 0,945 → **0,964**, micro F1
  0,936 → **0,937**, precision không đổi. Xem mục 34 của `docs/verification.md`.

### Thêm

- `vietpii-eval --decode-percent`: chấm điểm với percent-encoding đã giải, để đo
  riêng phần recall mất vì query string và log đã mã hóa. Mặc định **tắt**, như
  engine và CLI, để file nền vẫn so sánh được.

## [0.1.0-rc.4]

Gần như chỉ một chuyện: **độ chính xác trên dữ liệu thật**. Trên bộ viết tay,
micro F1 đi từ 0,901 lên **0,936**, recall từ 0,854 lên **0,913**, macro F1 từ
0,848 lên **0,908**. Và không phải đổi precision lấy recall: micro precision còn
nhích lên 0,954 → **0,960**, còn `01-hard-negatives.txt` — 96 dòng không chứa
PII nào — vẫn ở precision **1,000**, đúng như ở rc.3.

Đọc con số ấy cho đúng. Trong 0,059 điểm recall tăng thêm, **0,005 là nhờ sửa ba
nhãn vàng sai**, phần còn lại mới là engine. Và một ô trong bảng không phải tiến
bộ gì cả: `PERSONAL_TAX_ID` recall 0,455 → 0,625 là **hoàn toàn** do ba nhãn ấy
được sửa — engine tìm đúng 5 ca cả trước lẫn sau. Ai đọc bảng per-entity nên
biết điều đó.

Dữ liệu sinh đứng nguyên 0,976 suốt. Đó là chủ ý chứ không phải trì trệ: bộ sinh
dùng chính từ điển của bộ nhận, nên nó không thấy được những gì bộ viết tay thấy.

### Thêm

- **Nhận địa chỉ IPv6.** Trước đây không có đường nào tới: IPv4 đi qua `DigitRun`
  vốn chỉ nối chữ số với dấu phân cách, nên một địa chỉ có dấu hai chấm và chữ
  hex không bao giờ thành một dãy. Phân tích giao cho `std::net::Ipv6Addr` —
  viết tay bộ phân tích IPv6 với tám nhóm, phép lược `::` và đuôi IPv4 nhúng là
  một lò đẻ bug. Phần việc thật nằm ở chỗ **siết lại cái gì được đưa cho nó**:
  `d::` vừa là `000d::` hợp lệ vừa là khúc giữa của `std::net` trong bất kỳ đoạn
  mã Rust nào, nên một ứng viên phải có hai dấu hai chấm và bốn chữ số hex. `::1`
  nằm ngoài ngưỡng ấy và không được nhận — đổi có lợi, vì một địa chỉ loopback
  không định danh ai.
- **Tách hai thực thể bị dán liền thành một dãy số.** Nối hai cột khi xuất file
  biến `079123456789` + `0912345678` thành một dãy 22 chữ số mà không recognizer
  nào nhận — mất trắng hai nhãn chứ không phải sai biên. Dấu phân cách, thứ duy
  nhất chứng minh được ranh giới, chính là thứ bị xóa; nên điều kiện là **cả hai
  nửa cùng qua phép kiểm cấu trúc của riêng nó** (số định danh 12 số, hoặc số
  điện thoại có đầu số trong quy hoạch kho số) và **chỉ tách được đúng một
  cách**. Thực thể chỉ sống bằng từ khóa không được dự phần. Đo trên 200 000 dãy
  chữ số đều mỗi độ dài: tách được 0,36 % ở 20 số, 0,03 % ở 24 số.
- **Thẻ American Express 15 số**, khi có nhãn thẻ trong ngữ cảnh. Cổng từ khóa
  là bắt buộc: bỏ nó ra thì mọi IMEI mở đầu 34/37 thành thẻ ngân hàng, và bộ dữ
  liệu sinh có đúng hai cái như vậy.
- **Thẻ BHYT in cách nhóm** (`HC4 79 0123456789`), dạng in thật trên thẻ.
- **Email viết tránh bot** (`ten (at) vi du (dot) com`). Địa chỉ dựng lại phải
  khớp trọn vẹn regex email thì mới nhận, và `normalized` mang bản đã gỡ ngụy
  trang.
- **Mã vùng đặt trong ngoặc** nối được với phần số theo sau: `(028) 3812 4477`.
- **Số sổ tiết kiệm** đọc như số tài khoản.
- **Ngày sinh đọc được tiêu đề cột**, như mười luật số khác vẫn làm.
- **Bộ đo cho phép một mẫu trải nhiều dòng** (`<<<` … `>>>`), nên một bảng tới
  engine dưới dạng một bảng. Trước đó `external.rs` tách mỗi dòng thành một mẫu,
  nên nhãn vàng hỏi "cột thứ tư là thực thể gì" trong khi trao cho engine một
  mẫu không mang nổi câu trả lời.

### Sửa

- **Nhãn `URL` không còn nuốt PII nằm trong nó.** Bỏ `Entity::Url` khỏi
  `drop_contained` mới là một nửa: `Url` vẫn đấu điểm trong `keep_best_of_overlaps`
  với số điểm cố định 0,70, nên PII dưới 0,70 trong một URL vẫn biến mất —
  `Person` 0,67 thua 0,03, rồi chính cái `Url` thắng nó lại bị lọc khỏi bộ mặc
  định, để lại con số không. `PHONE` 1,00, `EMAIL` 0,85 và `NATIONAL_ID` 0,95
  đều trên 0,70, nên bản vá đầu trông như đã xong. URL là một **chú thích**, không
  phải một khẳng định, nên nay nó xếp cuối bất kể điểm.
- **Từ khóa trong một ô bảng không còn rò sang ô bên cạnh.** Cửa sổ ngữ cảnh 56
  byte vượt qua vách ô như thể không có vách: với `| Nhân viên | BHXH | Ghi chú |`
  trên `| Đinh Nhâm | 0122334455 | 0987654321 |`, chữ BHXH cách số ở cột ghi chú
  chừng 40 byte, nên số ấy cũng bị đọc thành mã BHXH. Cửa sổ nay bị kẹp trong ô
  của chính nó, và **chỉ hẹp lại, không bao giờ nới ra**.
- **Một đối thủ không thể khớp dãy số thì không được phủ quyết cách đọc số điện
  thoại.** `028 3812 4477` là số cố định 11 chữ số: `company_tax` thoát sớm với
  mọi độ dài khác 10 và 13, `looks_like_social_id` đòi đúng 10, nhánh cá nhân
  cũng đòi 10 — không đối thủ nào trong danh sách đòi nổi dãy này. Vậy mà
  "chi nhanh" vẫn cộng 0,30 cho `CompanyTaxId`, vượt phần cộng của chính số điện
  thoại và dìm điểm xuống dưới ngưỡng, nên cả câu trả về không thực thể nào.
- **Span địa chỉ không còn nuốt tên người và dãy số bên cạnh.**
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
- **Gói npm không thể lên chợ mà thiếu README nữa.** `0.1.0-rc.2` đã lên đúng
  như vậy và trang gói trên npmjs.com trống trơn. README lọt vào tarball nhờ một
  luật ngầm của npm — README luôn được đóng gói dù `files` không kể tên nó — nên
  bản dựng tại máy trông y hệt nhau dù file có hay không, và lỗi chỉ hiện ra sau
  khi đã phát hành. `ci/check_package.py` nay chặn khi thiếu README và khi README
  ngắn bất thường. (Lúc viết mục này, thẻ `latest` trên npm còn trỏ `0.1.0-rc.2`,
  nên trang gói vẫn trống. Sau khi rc.4 lên chợ, `latest` được chuyển bằng tay
  sang rc.4 và trang hết trống — xem Trạng thái trong README.)
- **Tài liệu không còn mang số của bản cũ.** Tám file vẫn trích kết quả rc.3, và
  nặng nhất là các README của crate — thứ crates.io, PyPI và npm dựng thành
  trang gói. README của `vietpii-wasm` còn ghi bốn con số **recall của bộ viết
  tay** mà gọi chúng là "F1 đo trên bộ dữ liệu tự sinh"; trên dữ liệu sinh cả
  bốn loại ấy đều đúng 1,000.
- **`just lint` nay chặn đúng những gì CI chặn.** Recipe chạy y nguyên lệnh
  clippy của CI, từng ký tự một, mà vẫn thoát 0 trong khi CI thoát 1: `ci.yml`
  đặt `RUSTFLAGS: -D warnings` ở mức workflow còn recipe thì không, nên cùng một
  lint tới nơi với hai mức nghiêm khác nhau.
- Job đóng gói Windows và việc thử lại Maven chỉ khi lỗi là lỗi tải về, thay vì
  thử lại mọi thứ.

### Đổi

- `smoke/node-app` nay cài `vietpii-wasm@next` và nạp gói bằng một dòng
  `import`. Trước đây nó tự đọc byte .wasm để bù cho bản rc.2 chưa có
  `node.mjs`; rc.3 có rồi, nên cách nạp thủ công không còn đo đúng thứ cần đo.
- **Ba nhãn vàng đổi từ `PERSONAL_TAX_ID` sang `COMPANY_TAX_ID`.** Chúng là mã
  số thuế doanh nghiệp bị gán nhầm. `COMPANY_TAX_ID` không nằm trong bộ che mặc
  định nên không được chấm, vì vậy bộ đo đi từ 556 nhãn xuống 553.
- **Một nhãn vàng được ghi rõ trong dữ liệu là cần bật tuỳ chọn**, không phải
  cần luật tốt hơn: nhãn `PERSON` trên `Tran%20Thi%20Mai%20Khuyen` chỉ với tới
  được khi `decode_percent_encoding(true)`, mà bộ đo chạy cấu hình mặc định nơi
  nó cố ý tắt — `%` là ký tự bình thường trong văn xuôi ("giảm 20%"), và một
  công cụ che dữ liệu không nên lặng lẽ viết lại đầu vào của mình. Giữ nhãn lại
  vì nó ghim đúng cái giá của mặc định ấy.

### Không đưa vào

- **Mô hình NER: đã huấn luyện, đã đo, và quyết định không dùng.** 200 000 câu,
  ba epoch, 1 giờ 43 phút trên MPS. Dev đạt precision, recall và F1 đúng 1,0000
  trên 21 447 thực thể — và trên bộ viết tay **mọi checkpoint đều thua chế độ
  chỉ-luật**, thua cả lượt thử 3 000 câu trước đó: micro F1 0,750–0,787 so với
  0,901. Hai cột đi ngược chiều nhau: gấp 67 lần dữ liệu đẩy dev lên tuyệt đối
  và kéo bộ viết tay xuống. Không biến thể nào thắng kể cả ở **recall** — thứ
  duy nhất biện hộ cho việc có mô hình; nó không đánh đổi precision lấy recall
  mà **thua cả hai**. Và mọi biến thể đều kéo `01-hard-negatives.txt` từ
  precision 1,000 xuống **0,000**. Chi tiết trong `docs/ner.md`.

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
