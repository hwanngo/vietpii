# vietpii so với Presidio

5000 mẫu tổng hợp · 539,507 ký tự · khớp chặt (trùng cả nhãn lẫn khoảng).

**Cả ba cấu hình đo trên cùng dữ liệu sinh**, nên con số của `vietpii` ở đây cao
hơn số trên bộ viết tay (micro F1 0,942 — xem `docs/evaluation.md`). Phép so sánh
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
| presidio | 0.129 | **0.368** | 0.191 | 21.2s |
| presidio+regex | 0.148 | **0.513** | 0.230 | 21.6s |
| vietpii | 0.976 | **0.973** | 0.975 | 0.1s |

## Recall theo từng thực thể

| Thực thể | Vàng | presidio | presidio+regex | vietpii |
|---|---:|---:|---:|---:|
| BANK_ACCOUNT | 332 | 0.000 | 1.000 | 1.000 |
| CREDIT_CARD | 123 | 0.447 | 0.447 | 1.000 |
| EMAIL_ADDRESS | 632 | 0.859 | 0.859 | 1.000 |
| IP_ADDRESS | 274 | 1.000 | 1.000 | 1.000 |
| LICENSE_PLATE | 356 | 0.000 | 0.506 | 1.000 |
| LOCATION | 1701 | 0.000 | 0.000 | 0.940 |
| NATIONAL_ID | 807 | 0.000 | 1.000 | 1.000 |
| OLD_ID_CARD | 159 | 0.000 | 1.000 | 1.000 |
| PASSPORT | 314 | 0.000 | 0.000 | 1.000 |
| PERSON | 3698 | 0.342 | 0.342 | 0.953 |
| PERSONAL_TAX_ID | 124 | 0.000 | 0.000 | 1.000 |
| PHONE_NUMBER | 1852 | 0.904 | 0.919 | 0.998 |

### Nhãn chỉ xuất hiện ở phía dự đoán

Không có thực thể vàng nào mang những nhãn này: mọi kết quả ở đây đều là
báo thừa. Đó là phần lớn lý do precision của Presidio thấp — nó nhận ra
các loại giấy tờ của Mỹ/Anh trong những dãy số Việt Nam.

| Nhãn | presidio (số lần báo thừa) | presidio+regex (số lần báo thừa) | vietpii (số lần báo thừa) |
|---|---|---|---|
| DATE_TIME | 3071 | 3071 | — |
| MAC_ADDRESS | 94 | 94 | — |
| MEDICAL_LICENSE | 42 | 42 | — |
| NRP | 104 | 104 | — |
| UK_NHS | 60 | 60 | — |
| URL | 981 | 981 | — |
| US_BANK_NUMBER | 3842 | 3842 | — |
| US_DRIVER_LICENSE | 5533 | 5533 | — |
| US_ITIN | 13 | 13 | — |
| US_PASSPORT | 214 | 214 | — |
| US_SSN | 213 | 213 | — |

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
