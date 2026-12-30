<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii

> **In English:** detect and redact Vietnamese personal data (PII) in text —
> national ID, tax ID, phone, bank card, licence plate, person names, addresses
> and 13 more. Rules only by default: no model download, no network, no state
> kept between calls. The documentation below is in Vietnamese, the language of
> the data this library is built for.

Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt. Lõi viết bằng Rust,
gắn vào Python qua PyO3 và **nhả GIL** khi quét, nên chạy song song được bằng
thread thường.

Thư viện **kỹ thuật**, không phải tư vấn pháp lý. Dùng nó không tự làm hệ thống
của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.

## Cài

```bash
pip install vietpii
```

## Dùng

```python
import vietpii

text = "Chị Nguyễn Thị Hà, SĐT 0912345678"

for f in vietpii.analyze(text):
    print(f.entity, f.char_start, f.char_end, f.text, f.score)
# PERSON 4 17 Nguyễn Thị Hà 0.82
# PHONE 23 33 0912345678 0.75
```

### Che và khôi phục

```python
r = vietpii.redact(text)
r.text            # 'Chị <PERSON_1>, SĐT <PHONE_1>'
r.restore()       # 'Chị Nguyễn Thị Hà, SĐT 0912345678'

# Trả giá trị thật vào một câu trả lời do LLM sinh ra:
r.restore_in("Đã gọi <PHONE_1> cho <PERSON_1>.")
# 'Đã gọi 0912345678 cho Nguyễn Thị Hà.'
```

`r.mapping` là bảng ánh xạ, `r.is_fully_reversible` cho biết khôi phục được
toàn bộ hay không.

## Offset: đọc kỹ chỗ này

Mỗi `Finding` lộ **hai hệ tọa độ**, và nhầm chúng là lỗi dễ mắc nhất:

| | nghĩa | dùng với |
|---|---|---|
| `.start` / `.end` | **offset byte** của UTF-8 | `text.encode()` |
| `.char_start` / `.char_end` / `.char_span` | **chỉ số ký tự** Python | `text[...]` |

Với tiếng Việt hai hệ **luôn lệch nhau**, vì chữ có dấu chiếm nhiều byte. Cắt
chuỗi Python bằng `.start` sẽ ra đoạn sai, lệch đúng bằng số ký tự có dấu đứng
trước nó.

```python
text[f.char_start:f.char_end]            # đúng
text.encode()[f.start:f.end].decode()    # cũng đúng
text[f.start:f.end]                      # SAI
```

## API

| | |
|---|---|
| `analyze(text, **kw)` | danh sách `Finding` |
| `redact(text, **kw)` | một `Redaction` |
| `redact_jsonl(src, dst, field="text", operator="pseudonymize", strict=True)` | che một trường của tệp JSONL, trả về số dòng đã che. Dòng không che được thì ném `ValueError` và không ghi gì; `strict=False` chép nguyên dòng ấy |
| `entity_labels()` | 20 nhãn |
| `describe_entities()` | nhãn kèm mức nhạy cảm và bộ che mặc định |
| `Engine(**kw)` | giữ lại cấu hình: `analyze`, `analyze_batch`, `redact`, `entities` |
| `DEFAULT_THRESHOLD` | `0.40` |

Dùng `Engine` khi quét nhiều văn bản: nó dựng từ điển một lần. `analyze_batch`
nhả GIL cho cả lô.

## Presidio

```python
from presidio_analyzer.nlp_engine import NlpEngineProvider
from vietpii.presidio import build_analyzer

# Presidio luôn đòi một NlpEngine kể cả khi vietpii không dùng. Không có model
# spaCy nào cho tiếng Việt nên mượn model tiếng Anh; mọi kết quả vẫn do vietpii
# tìm ra.
nlp = NlpEngineProvider(nlp_configuration={
    "nlp_engine_name": "spacy",
    "models": [{"lang_code": "vi", "model_name": "en_core_web_lg"}],
}).create_engine()

analyzer = build_analyzer(language="vi", nlp_engine=nlp)
analyzer.analyze(text="SĐT 0912345678", language="vi")
```

`AnalyzerEngine()` trần **không chạy được**: registry mặc định chỉ khai `en` nên
`language="vi"` ném `KeyError: 'vi'`.

## Chất lượng và hạn chế

F1 0,996 trên dữ liệu tự sinh, **0,955** trên bộ viết tay. Lấy con số thứ hai
làm mốc. Công cụ **bỏ sót**: trên bộ viết tay, `PERSONAL_TAX_ID` có
recall 0,625, `SOCIAL_INSURANCE` 0,846. Chi tiết trong
[`docs/evaluation.md`](https://github.com/hwanngo/vietpii/blob/main/docs/evaluation.md).

Đỉnh bộ nhớ khoảng 40 lần kích thước đầu vào, nên hãy cắt nhỏ tài liệu rất lớn.

## Giấy phép

MIT hoặc Apache-2.0, tùy bạn chọn.
