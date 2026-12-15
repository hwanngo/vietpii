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

Chế độ chỉ-luật đạt F1 **0,942** cho `PERSON` và **0,944** cho `ADDRESS` trên bộ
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
vì mặc định. Chi tiết đầy đủ ở [`crates/vietpii-llm/README.md`](https://github.com/hwanngo/vietpii/blob/main/crates/vietpii-llm/README.md).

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

**Thư mục xuất ra có BỐN file, không phải ba.** Trọng số của một mô hình cỡ BERT
vượt giới hạn 2 GB của protobuf nên ONNX tách chúng ra ngoài:

```
model.onnx        108 KB   chỉ đồ thị
model.onnx.data   438 MB   trọng số, `model.onnx` trỏ vào đây
tokenizer.json    837 KB
labels.txt         40 B
```

Chép thiếu `model.onnx.data` thì `model.onnx` vô dụng. Và `.gitignore` phải chặn
nó riêng: luật `/models/*.onnx` **không** khớp `model.onnx.data`.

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

**Đo trên `--external`, không phải trên dữ liệu sinh.** Mô hình huấn luyện từ
`vietpii-gen` rồi chấm trên `vietpii-gen` là chấm khả năng thuộc lòng khuôn mẫu
của chính bộ sinh. Hai lượt chạy (2026-12-13, nền
`undertheseanlp/vietnamese-ner-v1.4.0a2`) đo hết mọi checkpoint:

| | dev F1 | ext P | ext R | **ext F1** | `PERSON` F1 | `ADDRESS` F1 |
|---|---:|---:|---:|---:|---:|---:|
| **chỉ luật** | — | **0,954** | **0,854** | **0,901** | **0,939** | **0,921** |
| 3 000 câu · 1 epoch | 0,9946 | 0,778 | 0,856 | 0,815 | 0,776 | 0,672 |
| 200 000 câu · epoch 1 | 0,9999 | 0,749 | 0,822 | 0,784 | 0,732 | 0,541 |
| 200 000 câu · epoch 2 ← **được chọn** | 1,0000 | 0,686 | 0,827 | 0,750 | 0,664 | 0,536 |
| 200 000 câu · epoch 3 | 1,0000 | 0,737 | 0,845 | 0,787 | 0,722 | 0,605 |

Hàng "chỉ luật" là **ảnh chụp tại lượt chạy ấy**, cố ý không cập nhật: so sánh
chỉ có nghĩa khi cả bảng đo trên cùng một bản engine. Số chỉ-luật hiện tại nằm ở
`docs/evaluation.md`.

Hai cột `dev F1` và `ext F1` đi **ngược chiều nhau**. Gấp 67 lần dữ liệu đẩy dev
từ 0,9946 lên 1,0000 tuyệt đối và kéo bộ viết tay từ 0,815 xuống 0,784.

Không một biến thể nào thắng chế độ chỉ-luật, kể cả ở **recall** — thứ duy nhất
biện hộ cho việc có mô hình. Chỉ-luật đạt 0,854; mô hình tốt nhất đạt 0,845. Nó
không đánh đổi precision lấy recall, nó **thua cả hai**. Và mọi biến thể đều kéo
`01-hard-negatives.txt` — 96 dòng không chứa PII nào — từ precision 1,000 xuống
**0,000**.

### `load_best_model_at_end` chọn đúng checkpoint tệ nhất

Không phải giả thuyết, là chuyện đã xảy ra. Dev bão hoà ở 1,000000 từ epoch 2,
nên `metric_for_best_model="recall"` phải phân xử một trận hoà — và nó giữ
checkpoint chạm mốc **trước**, tức epoch 2. Trên bộ viết tay epoch 2 là cái **tệ
nhất trong ba** (F1 0,750 so với 0,787 của epoch 3).

Đổi `metric_for_best_model` không chữa được: khi dev đã bão hoà thì mọi chỉ số
trên nó đều là hoà. Cái hỏng là **bộ dev**, không phải tiêu chí chọn.

### Nút thắt là phân bố, không phải cỡ mô hình

`crates/vietpii-eval/src/external.rs` đã ghi sẵn chẩn đoán này cho khâu **đo**:
bộ sinh bốc tên từ đúng từ điển mà recognizer tra, dựng câu từ đúng khuôn mà
context keyword biết. Huấn luyện trên chính bộ sinh ấy thì mô hình học đúng
những manh mối đó, chỉ nhanh và chắc hơn luật. Thêm epoch hay thêm dữ liệu chỉ
siết vòng lặp chặt hơn.

Muốn có mô hình đáng đưa vào thì dữ liệu train phải đến từ nguồn **không biết gì
về cách cài đặt** — và dù nguồn ấy là gì, `eval/external` vẫn phải là trọng tài
duy nhất. Dữ liệu tổng hợp từ một nguồn độc lập chỉ được dùng để train, không
bao giờ để đo; nếu không ta dựng lại đúng vòng lặp cũ, cao hơn một tầng.

Giá phải trả về tốc độ: cùng 300 mẫu, chỉ-luật mất **7 ms**, có NER mất
**27 169 ms**. Lượt 200k mất 1h43m trên M1 Max.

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
