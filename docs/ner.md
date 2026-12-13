# Nguồn dựa trên mô hình

Engine có **một** chỗ cắm cho mọi nguồn không phải luật: trait công khai
`vietpii::NerEngine`, nối vào bằng `EngineBuilder::ner(...)`. Hiện có hai bản
cài, ở hai trạng thái rất khác nhau.

| | đường chạy | mô hình | đã chạy thật |
|---|---|---|---|
| **ONNX** (feature `ner`, trong lõi) | ✅ có | ❌ **chưa huấn luyện cái nào** | ❌ |
| **LLM trên máy / mạng nội bộ** (crate `vietpii-llm`) | ✅ có | dùng model của bạn | ✅ Gemma-4-26B và Qwen4-35B qua llama.cpp |
| **LLM, từ Python** (gói `vietpii-llm`) | ✅ có | dùng model của bạn | ✅ qua server giả trên loopback |

Dù là nguồn nào, engine chỉ **thêm** kết quả vào danh sách, không bao giờ xóa
kết quả của luật — xem `## Những chỗ đã lường trước`. Nên một nguồn mô hình tệ
làm kết quả nhiễu hơn, chứ không làm mất những gì luật đã bắt được.

## Vì sao cả hai đều là tùy chọn, không phải mặc định

Chế độ chỉ-luật đạt F1 **0,939** cho `PERSON` và **0,921** cho `ADDRESS` trên bộ
viết tay (0,957 / 0,931 trên dữ liệu sinh) — vượt mục tiêu thiết kế 0,80. Và
nó:

- chạy trong WebAssembly (ONNX Runtime thì không, không dễ; LLM thì càng không);
- khởi động trong 0,3 µs, không tải gì;
- không thêm 400 MB phụ thuộc;
- **tái lập được** — cùng input cho cùng output, mãi mãi.

Mô hình bù cho những gì luật không thấy: tên không có trong từ điển, địa chỉ viết
tự do, câu thiếu từ khóa dẫn. Nhưng engine **không biết lúc nào nó sai** — nếu nó
biết một đoạn là PII mà nó bỏ sót thì nó đã không bỏ sót — nên **không có chế độ
"tự bật khi luật không đủ tốt"**. Người gọi quyết định, từng văn bản.

## ONNX: trạng thái thật

Thư viện có sẵn đường suy luận ONNX sau feature `ner`, và script fine-tune ở
`python/ner-train/`. **Chưa có mô hình nào được huấn luyện.** Nói rõ như vậy vì
một thư viện quảng cáo "có NER" mà không kèm mô hình thì người dùng sẽ mất thời
gian đi tìm.

| Phần | Trạng thái |
|---|---|
| Giải mã nhãn BIO thành span | ✅ 10 test |
| Cửa sổ trượt + gối, chọn nhãn tốt nhất cho mỗi token | ✅ có test |
| Ghép kết quả mô hình vào engine (ngưỡng, chồng lấn, allow-list) | ✅ 8 test với mô hình giả |
| Chống span hỏng do mô hình trả về | ✅ có test |
| Gọi ONNX Runtime thật | ⚠️ biên dịch được, **chưa chạy với mô hình thật** |
| Offset của tokenizer | ⚠️ đã phòng thủ (co về biên ký tự), chưa đối chiếu mô hình thật |

## LLM: trạng thái thật

Crate riêng `vietpii-llm`, **không** phải feature của lõi — để lựa chọn đưa văn
bản chưa che cho một model phải viết ra trong `Cargo.toml` của bạn, không lọt vào
vì mặc định. Chi tiết đầy đủ ở [`crates/vietpii-llm/README.md`](../crates/vietpii-llm/README.md).

Tóm lại những gì đáng biết ở đây:

- **Luật địa chỉ**: từ chối mọi địa chỉ định tuyến được trên internet công khai,
  kiểm trên IP đã phân giải. Mặc định chỉ loopback; mở ra mạng nội bộ phải viết
  tường minh. Không có tham số `base_url` nhận địa chỉ tùy ý.
- **Ba định dạng dây**: Ollama, tương thích OpenAI, tương thích Anthropic. Đó là
  *định dạng*, không phải nhà cung cấp.
- **Không tin offset của model**: model phải trả về *nguyên văn* đoạn nó thấy, và
  crate tự tìm lại đoạn đó trong văn bản gốc. Đoạn không có thật thì bỏ.
- **Hàng rào chống câu chèn**: dữ liệu nằm giữa hai mốc mang nhãn sinh lúc gọi;
  trần độ dài theo từng thực thể. Những gì hàng rào **không** chữa được cũng ghi
  rõ ở đó.
- **Không tất định**: đừng dùng kết quả của model làm bằng chứng tuân thủ.
- Thông lượng kém phần luật bốn đến năm bậc.

## Mô hình nền

`--base` nhận cả một encoder trần lẫn một checkpoint NER đã huấn luyện sẵn. Ba
đường đã kiểm (ngày 2026-12-13, hỏi thẳng API của Hugging Face):

| `--base` | Giấy phép | Tải không cần đăng nhập | Cần `--segment` |
|---|---|---|---|
| `undertheseanlp/vietnamese-ner-v1.4.0a2` | Apache-2.0 | ✅ | ❌ |
| `FacebookAI/xlm-roberta-base` | MIT | ✅ | ❌ |
| `vinai/phobert-base` | MIT | **❌ bị gate** | ✅ |

**`vinai/phobert-base` bị gate.** `GET .../resolve/main/config.json` trả **401**
và API khai `gated: "auto"`, nên công thức dưới đây **không chạy nguyên văn** với
mặc định của `train.py`: phải có tài khoản Hugging Face, chấp nhận điều khoản,
rồi `huggingface-cli login`.

**`undertheseanlp/vietnamese-ner-v1.4.0a2` không cần tách từ.** Vocab của nó có
38 168 token, **0 token chứa `_`** và 12 189 token `##` — tức WordPiece trên văn
bản chưa tách từ, khác PhoBERT. Nên đường này bỏ được cả VnCoreNLP lẫn Java.
Đổi lại: README của model không nói nó huấn luyện trên dữ liệu gì.

**Về `phobert-base-v2`:** `train.py` từ chối thẳng tên này, lý do ghi là AGPL v3.
Hai tín hiệu công khai lại nói khác — Hugging Face gắn thẻ `license:mit`, và repo
`VinAIResearch/PhoBERT` trên GitHub là MIT. File `LICENSE` trong chính repo model
thì **không đọc được vì nằm sau cổng gate**, nên mâu thuẫn này chưa ngã ngũ. Chỗ
chặn vẫn giữ: sai theo hướng thận trọng chỉ tốn một model nền, không tốn rủi ro
giấy phép.

PhoBERT cần **tách từ** trước khi tokenize (`--segment`, qua VnCoreNLP, cần
Java); hai lựa chọn kia thì không.

### Xuất phát từ một checkpoint NER

Checkpoint NER sẵn có mang đầu phân loại của **bộ nhãn của nó** — underthesea là
9 nhãn `PER/LOC/ORG/MISC` — còn vietpii cần 5. `train.py` nạp được nhờ
`ignore_mismatched_sizes=True`, và **đầu cũ bị vứt**: cái giữ lại là phần thân
encoder, vốn đã quen việc gán nhãn chuỗi. Đó là toàn bộ cái lợi; đừng mong nó
mang theo tri thức về nhãn.

Cờ ấy nuốt im mọi lệch kích thước, kể cả lệch do gõ nhầm `--base`, nên
`describe_discarded_head` in ra đúng cái gì vừa bị bỏ. Hàm này có test riêng,
cùng lý do `align_labels` có: hỏng ở đây thì không báo gì, chỉ học sai.

`ADDRESS` **không phải** `LOC`. Đừng ánh xạ nhãn cũ sang nhãn mới.

## Huấn luyện

```bash
cargo run --release -p vietpii-gen -- -n 200000 --seed 1 --bio -o data/train.jsonl
cargo run --release -p vietpii-gen -- -n 20000  --seed 2 --bio -o data/dev.jsonl

cd python/ner-train
pip install -r requirements.txt
python train.py --train ../../data/train.jsonl --dev ../../data/dev.jsonl --out out/ \
  --base undertheseanlp/vietnamese-ner-v1.4.0a2
python export_onnx.py --model out/ --out ../../models/vietpii-ner
```

`--base` ở đây là một checkpoint NER sẵn có, nên **không cần `--segment`**. Bỏ
`--base` đi thì `train.py` dùng mặc định `vinai/phobert-base`, vốn bị gate và cần
`--segment` — xem [Mô hình nền](#mô-hình-nền).

`export_onnx.py` **tự kiểm sau khi xuất**: chạy cả PyTorch và ONNX trên cùng mấy
câu rồi so nhãn, và dừng nếu lệch. Xuất sai mô hình là kiểu lỗi không lộ ra cho
tới khi chất lượng tụt mà không ai hiểu vì sao.

Mô hình chỉ học `PERSON` và `ADDRESS`. 15 thực thể còn lại đã được luật xử lý
chính xác hơn và chắc chắn hơn; thêm chúng vào mô hình chỉ làm nhiễu.

## Dùng

```bash
# ort nạp động libonnxruntime
export ORT_DYLIB_PATH=/path/to/libonnxruntime.so
cargo build --features ner
```

```rust
use vietpii::{Engine, ner::OnnxNer};

let engine = Engine::builder()
    .ner(OnnxNer::from_dir("models/vietpii-ner")?)
    .build()?;
```

Thư mục mô hình cần đúng ba file:

```
model.onnx       trục batch và sequence để động
tokenizer.json   tokenizer dạng `fast` của HuggingFace
labels.txt       một nhãn mỗi dòng, đúng thứ tự đầu ra của mô hình
```

## Phải đo trước khi dùng

```bash
ORT_DYLIB_PATH=... cargo run --release -p vietpii-eval --features ner -- \
  -n 20000 --seed 3 --ner models/vietpii-ner --baseline eval/baseline.json
```

Dùng **chính bộ đo của chế độ chỉ-luật**, nên hai con số đặt cạnh nhau được.
Nếu mô hình không nâng được recall của `PERSON`/`ADDRESS` thì **không đáng đưa
vào**: nó đánh đổi 400 MB phụ thuộc và khả năng chạy trong WASM.

## Những chỗ đã lường trước

**Mô hình lỗi không được làm sập `analyze`.** `OnnxNer::predict` nuốt lỗi và trả
về danh sách rỗng: mất mô hình là mất recall, không phải mất dịch vụ.

**Span hỏng.** Mô hình có thể trả về span ngược, vượt độ dài, hoặc lệch biên ký
tự UTF-8. Engine lọc và co lại; có test cho cả bốn kiểu.

**`I-` mồ côi** (không có `B-` đứng trước) **được mở thành thực thể mới**, không
bị bỏ. Mô hình đã nói ở đây có PII, và bỏ sót nguy hiểm hơn che nhầm.

**Văn bản dài** được cắt thành cửa sổ 256 token, gối 48 token. Mỗi token lấy
nhãn từ cửa sổ đặt nó **xa biên nhất**, vì ở đó nó có đủ ngữ cảnh hai phía.

**Suy luận là tuần tự trong một văn bản** (`Session::run` của `ort` cần `&mut`,
nên session nằm trong `Mutex`). Song song hóa ở mức văn bản, qua `analyze_batch`.
