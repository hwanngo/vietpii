<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii-cli

> **In English:** command-line tool to find and redact Vietnamese personal data
> (PII) in text — national ID, phone, address, person names and 16 other entity
> types. Reads stdin or a file, writes a human table or JSON. Rules only, no
> network, no model download. Documentation below is in Vietnamese, the language
> of the data this tool is built for.

Công cụ dòng lệnh của [`vietpii`](https://crates.io/crates/vietpii): tìm và che
dữ liệu cá nhân trong văn bản tiếng Việt.

Công cụ **kỹ thuật**, không phải tư vấn pháp lý. Dùng nó không tự làm hệ thống
của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.

## Cài

```bash
cargo install vietpii-cli
```

Binary tên là `vietpii`.

## Dùng

### Xem thư viện tìm được gì

```bash
echo "Anh Trần Văn Minh, CCCD 001199012345, gọi 0912345678." | vietpii analyze
```

```
THỰC THỂ              ĐẦU   CUỐI   ĐIỂM  GIÁ TRỊ
PERSON                  4     20   0.82  "Trần Văn Minh" (dòng 1)
                  chuẩn hóa: tran van minh
NATIONAL_ID            27     39   0.95  "001199012345" (dòng 1)
PHONE                  47     57   0.75  "0912345678" (dòng 1)
                  chuẩn hóa: +84912345678

3 thực thể
```

Cột `ĐẦU`/`CUỐI` là **offset byte**. Thêm `--explain` để xem vì sao mỗi kết quả
được chấm điểm như vậy, `--json` để lấy máy đọc.

### Che

```bash
echo "Anh Trần Văn Minh gọi 0912345678." | vietpii redact
# Anh <PERSON_1> gọi <PHONE_1>.
```

Mặc định là `pseudonymize`: bí danh nhất quán và **khôi phục được**. Các cách
khác qua `--operator`:

| | kết quả | khôi phục được |
|---|---|---|
| `label` | `<PHONE>` | không |
| `remove` | xóa hẳn | không |
| `mask` | `*******1234` | không |
| `hash` | `<PHONE:3f9a1c>`, cần `--key-file` hoặc `--key` | không |
| `pseudonymize` | `<PHONE_1>` (mặc định) | **có** |

Nên đưa khóa HMAC qua `--key-file khoa.txt`: khóa viết ở `--key` hiện ra trong danh sách
tiến trình và lịch sử shell. Khóa rỗng bị từ chối.

### Khôi phục

```bash
vietpii redact --operator pseudonymize --mapping m.json input.txt > out.txt
vietpii restore --mapping m.json out.txt
```

Bảng ánh xạ chứa toàn bộ giá trị gốc, nên trên Unix nó được ghi với quyền `0600`.

Với `remove`, `mask`, `hash`, công cụ **cảnh báo** rằng bảng ánh xạ chỉ để tra
cứu chứ không khôi phục được.

### Tệp JSONL

```bash
vietpii redact --jsonl --field message --mapping m.json logs.jsonl > out.jsonl
vietpii restore --mapping m.json out.jsonl
```

Chỉ **chuỗi ở cấp ngoài cùng** tên là `--field` được che; phần còn lại của dòng giữ
nguyên. Dòng không có trường ấy vẫn được in ra nguyên vẹn, nhưng lệnh báo ở stderr và kết
thúc với **mã thoát khác 0**. Gặp dòng không phải JSON thì lệnh dừng ở đó; bảng ánh xạ vẫn
được ghi cho những dòng đã in. Nửa cặp surrogate (`\ud83d` đứng một mình) thành U+FFFD. Bí danh đánh số lại ở mỗi dòng, nên khi khôi phục phải giữ đủ số dòng và thứ tự.

### Xem danh sách thực thể

```bash
vietpii entities
```

In cả 20 nhãn kèm mức nhạy cảm và nhãn nào nằm trong bộ che mặc định (18 trong
20; `COMPANY_TAX_ID` và `URL` không phải PII cá nhân nên không che).

## Tùy chọn đáng biết

- `--entities PHONE,EMAIL,NATIONAL_ID` — chỉ bật những nhãn này.
- `--threshold 0.4` — ngưỡng điểm. Thấp hơn thì bắt nhiều hơn và báo thừa nhiều
  hơn. Mặc định 0.4.
- `--allow` — giá trị không bao giờ che (tổng đài, email hỗ trợ). Lặp lại được.
- `--decode-percent` — giải percent-encoding trước khi quét (`%20`, `%E1%BA%A7`),
  cho log và query string. Mặc định **tắt**, vì `%` trong văn xuôi ("giảm 20%")
  là chuyện bình thường.

## Chất lượng và hạn chế

Xem [`README` của thư viện](https://github.com/hwanngo/vietpii#readme). Tóm tắt:
F1 0,996 trên dữ liệu tự sinh và 0,955 trên bộ viết tay — **hai con số nói hai
chuyện khác nhau**, và con số thứ hai mới gần thực tế.

## Giấy phép

MIT hoặc Apache-2.0, tùy bạn chọn.
