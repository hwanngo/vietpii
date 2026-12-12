#!/usr/bin/env python3
"""Xuất mô hình đã fine-tune sang ONNX, dạng mà `vietpii --features ner` nạp được.

    python export_onnx.py --model out/ --out ../../models/vietpii-ner

Thư mục đầu ra có đúng ba file mà `OnnxNer::from_dir` cần:

    model.onnx       đồ thị, trục batch và trục sequence để động
    tokenizer.json   tokenizer dạng `tokenizers` nhanh
    labels.txt       một nhãn mỗi dòng, theo thứ tự đầu ra của mô hình

Script tự kiểm lại sau khi xuất: chạy cả PyTorch và ONNX trên cùng một câu rồi so
nhãn. Nếu lệch thì việc xuất đã sai, và sai kiểu đó sẽ không lộ ra cho tới khi
chất lượng tụt mà không ai hiểu vì sao.
"""

from __future__ import annotations

import argparse
import shutil
from pathlib import Path

CHECK_SENTENCES = [
    "Anh Nguyễn Văn An ở số 12 đường Lê Lợi, phường Bến Nghé, Quận 1",
    "Chị Trần Thị Mai, địa chỉ thôn Đoài, xã Yên Phú, huyện Yên Mỹ",
    "Một câu không có thông tin cá nhân nào cả.",
]


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--model", required=True, help="thư mục mô hình từ train.py")
    ap.add_argument("--out", required=True, help="thư mục đích")
    ap.add_argument("--opset", type=int, default=17)
    ap.add_argument("--max-len", type=int, default=256, dest="max_len")
    args = ap.parse_args()

    import numpy as np
    import torch
    from transformers import AutoModelForTokenClassification, AutoTokenizer

    src = Path(args.model)
    dst = Path(args.out)
    dst.mkdir(parents=True, exist_ok=True)

    tokenizer = AutoTokenizer.from_pretrained(src)
    model = AutoModelForTokenClassification.from_pretrained(src).eval()

    labels_src = src / "labels.txt"
    if labels_src.exists():
        shutil.copy(labels_src, dst / "labels.txt")
    else:
        # Lấy từ config của mô hình nếu train.py không ghi ra.
        id2label = model.config.id2label
        order = [id2label[i] for i in sorted(id2label)]
        (dst / "labels.txt").write_text("\n".join(order) + "\n", encoding="utf-8")

    tok_src = src / "tokenizer.json"
    if not tok_src.exists():
        raise SystemExit(
            f"{tok_src} không có. Mô hình nền này không có tokenizer dạng `fast`; "
            "lõi Rust cần tokenizer.json. Chuyển sang một mô hình nền có fast tokenizer."
        )
    shutil.copy(tok_src, dst / "tokenizer.json")

    enc = tokenizer(CHECK_SENTENCES[0], return_tensors="pt", truncation=True,
                    max_length=args.max_len)
    onnx_path = dst / "model.onnx"
    torch.onnx.export(
        model,
        (enc["input_ids"], enc["attention_mask"]),
        str(onnx_path),
        input_names=["input_ids", "attention_mask"],
        output_names=["logits"],
        # Trục động: lõi Rust cắt văn bản thành cửa sổ dài khác nhau.
        dynamic_axes={
            "input_ids": {0: "batch", 1: "sequence"},
            "attention_mask": {0: "batch", 1: "sequence"},
            "logits": {0: "batch", 1: "sequence"},
        },
        opset_version=args.opset,
        do_constant_folding=True,
    )
    print(f"đã ghi {onnx_path} ({onnx_path.stat().st_size / 1e6:.1f} MB)")

    # --- tự kiểm: PyTorch và ONNX phải cho cùng nhãn ---
    import onnxruntime as ort

    sess = ort.InferenceSession(str(onnx_path), providers=["CPUExecutionProvider"])
    mismatch = 0
    for sentence in CHECK_SENTENCES:
        enc = tokenizer(sentence, return_tensors="pt", truncation=True,
                        max_length=args.max_len)
        with torch.no_grad():
            torch_labels = model(**enc).logits.argmax(-1)[0].tolist()
        onnx_logits = sess.run(
            ["logits"],
            {
                "input_ids": enc["input_ids"].numpy().astype(np.int64),
                "attention_mask": enc["attention_mask"].numpy().astype(np.int64),
            },
        )[0]
        onnx_labels = onnx_logits.argmax(-1)[0].tolist()
        if torch_labels != onnx_labels:
            mismatch += 1
            print(f"  LỆCH: {sentence!r}\n    torch={torch_labels}\n    onnx ={onnx_labels}")

    if mismatch:
        raise SystemExit(f"{mismatch}/{len(CHECK_SENTENCES)} câu cho nhãn khác nhau: xuất sai")
    print(f"tự kiểm xong: {len(CHECK_SENTENCES)}/{len(CHECK_SENTENCES)} câu khớp")
    print(f"\nnạp bằng: OnnxNer::from_dir({str(dst)!r})")


if __name__ == "__main__":
    main()
