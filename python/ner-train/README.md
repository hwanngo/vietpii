# Fine-tune mô hình NER cho vietpii

Chế độ chỉ-luật đã đạt F1 0,989 (PERSON) và 0,999 (ADDRESS) trên bộ test tổng hợp, 0,956 cho cả hai
trên bộ viết tay.
Mô hình thêm vào để xử lý những gì luật không thấy: tên không có trong từ điển,
địa chỉ viết tự do, câu thiếu từ khóa dẫn.

**Chưa có mô hình nào được huấn luyện.** Thư mục này là công cụ để tạo ra nó.

## Toàn bộ quy trình

```bash
# 1. Sinh dữ liệu huấn luyện (tất cả đều tổng hợp)
cargo run --release -p vietpii-gen -- -n 200000 --seed 1 --bio -o data/train.jsonl
cargo run --release -p vietpii-gen -- -n 20000  --seed 2 --bio -o data/dev.jsonl
cargo run --release -p vietpii-gen -- -n 20000  --seed 3 --bio -o data/test.jsonl

# 2. Huấn luyện (từ đây trở đi chạy trong thư mục này)
cd python/ner-train
pip install -r requirements.txt
python train.py --train ../../data/train.jsonl --dev ../../data/dev.jsonl --out out/

# 3. Xuất ONNX + labels.txt
python export_onnx.py --model out/ --out ../../models/vietpii-ner

# 4. Đo lại bằng chính bộ đo của thư viện, có mô hình
ORT_DYLIB_PATH=/path/to/libonnxruntime.dylib \
  cargo run --release -p vietpii-eval --features ner -- \
  -n 20000 --seed 3 --ner ../../models/vietpii-ner --baseline ../../eval/baseline.json
```

Bước 4 là bước quan trọng: nó so mô hình với **chính đường đo đã dùng cho chế độ
chỉ-luật**, nên con số có thể đặt cạnh nhau. Nếu mô hình không nâng được recall
của PERSON/ADDRESS thì không đáng đưa vào 0.1.

## Mô hình nền

Mặc định `vinai/phobert-base` (giấy phép MIT).

**Không dùng `phobert-base-v2`**: nó là AGPL v3, không tương thích với thư viện
MIT/Apache-2.0 này. Đây là quyết định đã ghi trong kế hoạch.

PhoBERT cần **tách từ** (word segmentation) trước khi tokenize, vì nó được huấn
luyện trên văn bản đã tách từ. `--segment` bật phần này qua `py_vncorenlp`. Không
bật thì chất lượng giảm, nhưng pipeline vẫn chạy — hữu ích khi thử nhanh.

Lựa chọn khác: `--base xlm-roberta-base` (MIT, không cần tách từ, nặng hơn).

## Dữ liệu

Toàn bộ do `vietpii-gen` sinh ra; tên người được ghép ngẫu nhiên từ từ điển họ, đệm,
tên của `vietpii`. Nhãn BIO lấy trực tiếp từ bộ sinh nên không có lỗi
gán nhãn tay.

Hệ quả phải nói rõ: dữ liệu tổng hợp dễ hơn dữ liệu thật, nên điểm đo được sẽ
cao hơn thực tế.
