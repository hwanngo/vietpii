# vietpii so với Presidio

400 mẫu tổng hợp · 47,635 ký tự · khớp chặt (trùng cả nhãn lẫn khoảng).

**Cả ba cấu hình đo trên cùng dữ liệu sinh**, nên con số của `vietpii` ở đây cao
hơn số trên bộ viết tay (micro F1 0,936 — xem `docs/evaluation.md`). Phép so sánh
vẫn có nghĩa, vì ba cấu hình chịu cùng một lợi thế; chỉ đừng trích riêng con số
`vietpii` ra khỏi bảng này.

## Tổng hợp

| Cấu hình | Precision | **Recall** | F1 | Thời gian |
|---|---:|---:|---:|---:|
| presidio | 0.136 | **0.367** | 0.198 | 1.9s |
| presidio+regex | 0.160 | **0.526** | 0.245 | 1.8s |
| vietpii | 0.971 | **0.969** | 0.970 | 0.0s |

## Recall theo từng thực thể

| Thực thể | Vàng | presidio | presidio+regex | vietpii |
|---|---:|---:|---:|---:|
| BANK_ACCOUNT | 38 | 0.000 | 1.000 | 1.000 |
| CREDIT_CARD | 16 | 0.625 | 0.625 | 1.000 |
| EMAIL_ADDRESS | 75 | 0.773 | 0.773 | 1.000 |
| IP_ADDRESS | 49 | 1.000 | 1.000 | 1.000 |
| LICENSE_PLATE | 38 | 0.000 | 0.526 | 1.000 |
| LOCATION | 154 | 0.000 | 0.000 | 0.890 |
| NATIONAL_ID | 80 | 0.000 | 1.000 | 1.000 |
| OLD_ID_CARD | 13 | 0.000 | 1.000 | 1.000 |
| PASSPORT | 29 | 0.000 | 0.000 | 1.000 |
| PERSON | 309 | 0.333 | 0.333 | 0.958 |
| PERSONAL_TAX_ID | 21 | 0.000 | 0.000 | 1.000 |
| PHONE_NUMBER | 152 | 0.901 | 0.928 | 1.000 |

### Nhãn chỉ xuất hiện ở phía dự đoán

Không có thực thể vàng nào mang những nhãn này: mọi kết quả ở đây đều là
báo thừa. Đó là phần lớn lý do precision của Presidio thấp — nó nhận ra
các loại giấy tờ của Mỹ/Anh trong những dãy số Việt Nam.

| Nhãn | presidio (số lần báo thừa) | presidio+regex (số lần báo thừa) | vietpii (số lần báo thừa) |
|---|---|---|---|
| DATE_TIME | 288 | 288 | — |
| MEDICAL_LICENSE | 3 | 3 | — |
| NRP | 6 | 6 | — |
| UK_NHS | 8 | 8 | — |
| URL | 107 | 107 | — |
| US_BANK_NUMBER | 339 | 339 | — |
| US_DRIVER_LICENSE | 440 | 440 | — |
| US_ITIN | 2 | 2 | — |
| US_PASSPORT | 20 | 20 | — |
| US_SSN | 20 | 20 | — |

## Đọc bảng này thế nào

- Dữ liệu là **tổng hợp**, dễ hơn dữ liệu thật: mọi con số đều cao hơn thực tế.
- Dữ liệu do bộ sinh của vietpii tạo ra, nên hợp với giả định của vietpii hơn.
  Đây là thiên lệch có thật, không khử được bằng cách chạy lại.
- Presidio mặc định không được thiết kế cho tiếng Việt. Điểm thấp nói lên
  điều đó, không nói rằng Presidio là công cụ kém.
- Recall là chỉ số chính: bỏ sót PII nguy hiểm hơn che nhầm.
- Chỉ so trên bộ thực thể vietpii che theo mặc định; `URL` và `COMPANY_TAX_ID`
  bị loại vì vietpii xếp chúng là *không phải dữ liệu cá nhân*.

Tái lập:

```bash
cargo run --release -p vietpii-gen -- -n 5000 --seed 42 -o /tmp/test.jsonl
python bench/compare_presidio.py --data /tmp/test.jsonl --md bench/comparison.md
```
