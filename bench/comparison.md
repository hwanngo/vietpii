# vietpii so với Presidio

5000 mẫu tổng hợp · 537,780 ký tự · khớp chặt (trùng cả nhãn lẫn khoảng).

**Cả ba cấu hình đo trên cùng dữ liệu sinh**, nên con số của `vietpii` ở đây cao
hơn số trên bộ viết tay (micro F1 0,944 — xem `docs/evaluation.md`). Phép so sánh
vẫn có nghĩa, vì ba cấu hình chịu cùng một lợi thế; chỉ đừng trích riêng con số
`vietpii` ra khỏi bảng này.

Bảng chỉ so trên **12** thực thể, không phải cả 18 thực thể che sẵn: sáu loại còn
lại (`DRIVER_LICENSE`, `DATE_OF_BIRTH`, `DEVICE_ID`, `SOCIAL_INSURANCE`,
`HEALTH_INSURANCE`, `GEO_LOCATION`) không có đối ứng nào ở Presidio, nên một dòng
recall 0,000 cho chúng sẽ đọc thành lời chê Presidio về thứ Presidio chưa bao giờ
nhận làm. Loại chúng ra là để bảng công bằng, không phải để đẹp số.

## Tổng hợp

| Cấu hình | Precision | **Recall** | F1 | Thời gian |
|---|---:|---:|---:|---:|
| presidio | 0.130 | **0.369** | 0.193 | 21.2s |
| presidio+regex | 0.148 | **0.512** | 0.230 | 21.5s |
| vietpii | 0.976 | **0.973** | 0.974 | 0.1s |

## Recall theo từng thực thể

| Thực thể | Vàng | presidio | presidio+regex | vietpii |
|---|---:|---:|---:|---:|
| BANK_ACCOUNT | 332 | 0.000 | 1.000 | 1.000 |
| CREDIT_CARD | 127 | 0.449 | 0.449 | 1.000 |
| EMAIL_ADDRESS | 625 | 0.861 | 0.861 | 1.000 |
| IP_ADDRESS | 280 | 1.000 | 1.000 | 1.000 |
| LICENSE_PLATE | 347 | 0.000 | 0.516 | 1.000 |
| LOCATION | 1686 | 0.000 | 0.000 | 0.940 |
| NATIONAL_ID | 795 | 0.000 | 1.000 | 1.000 |
| OLD_ID_CARD | 151 | 0.000 | 1.000 | 1.000 |
| PASSPORT | 296 | 0.000 | 0.000 | 1.000 |
| PERSON | 3730 | 0.337 | 0.337 | 0.953 |
| PERSONAL_TAX_ID | 128 | 0.000 | 0.000 | 1.000 |
| PHONE_NUMBER | 1881 | 0.902 | 0.918 | 0.997 |

### Nhãn chỉ xuất hiện ở phía dự đoán

Không có thực thể vàng nào mang những nhãn này: mọi kết quả ở đây đều là
báo thừa. Đó là phần lớn lý do precision của Presidio thấp — nó nhận ra
các loại giấy tờ của Mỹ/Anh trong những dãy số Việt Nam.

| Nhãn | presidio (số lần báo thừa) | presidio+regex (số lần báo thừa) | vietpii (số lần báo thừa) |
|---|---|---|---|
| DATE_TIME | 3102 | 3102 | — |
| MAC_ADDRESS | 92 | 92 | — |
| MEDICAL_LICENSE | 51 | 51 | — |
| NRP | 101 | 101 | — |
| UK_NHS | 60 | 60 | — |
| URL | 979 | 979 | — |
| US_BANK_NUMBER | 3871 | 3871 | — |
| US_DRIVER_LICENSE | 5487 | 5487 | — |
| US_ITIN | 11 | 11 | — |
| US_PASSPORT | 204 | 204 | — |
| US_SSN | 203 | 203 | — |

## Đọc bảng này thế nào

- Dữ liệu là **tổng hợp**, dễ hơn dữ liệu thật: mọi con số đều cao hơn thực tế.
- Dữ liệu do bộ sinh của vietpii tạo ra, nên hợp với giả định của vietpii hơn.
  Đây là thiên lệch có thật, không khử được bằng cách chạy lại.
- Presidio mặc định không được thiết kế cho tiếng Việt. Điểm thấp nói lên
  điều đó, không nói rằng Presidio là công cụ kém.
- Recall là chỉ số chính: bỏ sót PII nguy hiểm hơn che nhầm.
- Chỉ so trên 12 thực thể có đối ứng hai phía; `URL` và `COMPANY_TAX_ID` bị loại
  vì vietpii xếp chúng là *không phải dữ liệu cá nhân*, còn sáu loại khác bị loại
  vì Presidio không có bộ nhận nào tương ứng (xem đầu tệp).

Tái lập:

```bash
cargo run --release -p vietpii-gen -- -n 5000 --seed 42 -o /tmp/test.jsonl
python bench/compare_presidio.py --data /tmp/test.jsonl --limit 5000 \
    --md bench/comparison.md
```
