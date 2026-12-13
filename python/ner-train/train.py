#!/usr/bin/env python3
"""Fine-tune một mô hình token-classification cho bộ nhãn của vietpii.

Đầu vào là JSONL do ``vietpii-gen --bio`` sinh ra: mỗi dòng có ``tokens`` và
``tags``. Đầu ra là một thư mục mô hình của ``transformers`` cộng ``labels.txt``.

    python train.py --train data/train.jsonl --dev data/dev.jsonl --out out/

Điểm dễ sai nhất trong pipeline này là **gióng nhãn sau khi tokenize**: một từ
tách thành nhiều subword, và chỉ subword đầu được giữ nhãn, các subword sau nhận
-100 để không tính vào loss. Làm sai chỗ này thì mô hình vẫn huấn luyện được,
chỉ là học sai, và không có lỗi nào báo ra. Vì vậy ``align_labels`` có test riêng
ở ``test_train.py``.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path

#: Nhãn thực thể mô hình học. Phải khớp nhãn của vietpii (``Entity::from_str``).
#: Chỉ những thực thể mà mô hình giúp được: phần còn lại đã do luật xử lý tốt
#: hơn và chắc chắn hơn.
ENTITIES = ["PERSON", "ADDRESS"]

#: Bộ nhãn BIO, thứ tự này là thứ tự ghi vào ``labels.txt``.
LABELS = ["O"] + [f"{p}-{e}" for e in ENTITIES for p in ("B", "I")]
LABEL2ID = {label: i for i, label in enumerate(LABELS)}

#: Nhãn bị bỏ qua khi tính loss.
IGNORE = -100


def read_jsonl(path: str | Path) -> list[dict]:
    """Đọc JSONL của vietpii-gen, giữ lại ``tokens`` và nhãn BIO.

    ``vietpii-gen --bio`` đặt tên trường là ``labels``; ``tags`` được nhận như tên
    gọi khác để script dùng được với dữ liệu từ nguồn khác.
    """
    rows = []
    with open(path, encoding="utf-8") as fh:
        for n, line in enumerate(fh, 1):
            line = line.strip()
            if not line:
                continue
            row = json.loads(line)
            tags = row.get("labels") or row.get("tags")
            if "tokens" not in row or tags is None:
                raise ValueError(
                    f"{path}:{n}: thiếu tokens/labels — sinh dữ liệu với "
                    "`vietpii-gen --bio`"
                )
            if len(row["tokens"]) != len(tags):
                raise ValueError(
                    f"{path}:{n}: tokens ({len(row['tokens'])}) và labels "
                    f"({len(tags)}) lệch độ dài"
                )
            rows.append({"tokens": row["tokens"], "tags": tags})
    if not rows:
        raise ValueError(f"{path}: không có dòng nào")
    return rows


def normalize_tag(tag: str) -> str:
    """Nhãn ngoài ENTITIES thì về ``O``.

    vietpii-gen gán nhãn cho cả 12 thực thể; mô hình chỉ học PERSON và ADDRESS,
    phần còn lại để luật làm. Nếu không chuẩn hóa ở đây thì ``LABEL2ID`` sẽ
    KeyError giữa lúc huấn luyện.
    """
    if tag == "O" or "-" not in tag:
        return "O"
    prefix, entity = tag.split("-", 1)
    return f"{prefix}-{entity}" if entity in ENTITIES else "O"


def describe_discarded_head(base_labels: dict, base: str) -> str | None:
    """Câu cần in khi `--base` mang sẵn một đầu phân loại khác bộ nhãn của ta.

    Trả ``None`` khi không có gì để nói: encoder trần (id2label giả dạng
    ``LABEL_0``) hoặc checkpoint tình cờ đúng số nhãn.

    Tách riêng ra đây vì ``ignore_mismatched_sizes=True`` nuốt lệch kích thước
    trong im lặng, kể cả lệch do gõ nhầm ``--base``; câu này là thứ duy nhất báo
    cho người chạy biết trọng số nào vừa bị vứt.
    """
    named = sorted({v for v in base_labels.values() if not v.startswith("LABEL_")})
    if not named or len(base_labels) == len(LABELS):
        return None
    return (
        f"`{base}` mang đầu phân loại {len(base_labels)} nhãn "
        f"({', '.join(named)}).\n"
        f"vietpii cần {len(LABELS)} nhãn ({', '.join(LABELS)}), nên đầu đó bị BỎ "
        "và thay bằng đầu mới khởi tạo ngẫu nhiên.\n"
        "Phần thân encoder được giữ — đó là toàn bộ cái lợi của việc xuất phát "
        "từ một checkpoint NER."
    )


def align_labels(tags: list[str], word_ids: list[int | None]) -> list[int]:
    """Gióng nhãn mức-từ sang nhãn mức-subword.

    * Subword **đầu tiên** của một từ nhận nhãn của từ đó.
    * Các subword sau nhận ``IGNORE`` để không tính vào loss.
    * ``B-X`` ở subword đầu, các subword sau của cùng từ vẫn là ``IGNORE`` (chứ
      không phải ``I-X``): chỉ dự đoán ở subword đầu được dùng khi giải mã.
    * Token đặc biệt (``word_ids`` là ``None``) nhận ``IGNORE``.
    """
    out: list[int] = []
    previous: int | None = None
    for wid in word_ids:
        if wid is None:
            out.append(IGNORE)
        elif wid != previous:
            out.append(LABEL2ID[normalize_tag(tags[wid])])
        else:
            out.append(IGNORE)
        previous = wid
    return out


def build_dataset(rows: list[dict], tokenizer, max_len: int):
    from datasets import Dataset

    def encode(batch):
        enc = tokenizer(
            batch["tokens"],
            is_split_into_words=True,
            truncation=True,
            max_length=max_len,
        )
        enc["labels"] = [
            align_labels(tags, enc.word_ids(i))
            for i, tags in enumerate(batch["tags"])
        ]
        return enc

    ds = Dataset.from_list(rows)
    return ds.map(encode, batched=True, remove_columns=["tokens", "tags"])


def compute_metrics(eval_pred):
    """Precision/recall/F1 mức thực thể, không phải mức token.

    Recall để trước vì đó là chỉ số chính: bỏ sót PII nguy hiểm hơn che nhầm.
    """
    import numpy as np
    from seqeval.metrics import classification_report, f1_score, precision_score, recall_score

    logits, labels = eval_pred
    preds = np.argmax(logits, axis=-1)

    true_labels, true_preds = [], []
    for pred_row, label_row in zip(preds, labels):
        keep = [(p, l) for p, l in zip(pred_row, label_row) if l != IGNORE]
        true_preds.append([LABELS[p] for p, _ in keep])
        true_labels.append([LABELS[l] for _, l in keep])

    print(classification_report(true_labels, true_preds, digits=4, zero_division=0))
    return {
        "recall": recall_score(true_labels, true_preds, zero_division=0),
        "precision": precision_score(true_labels, true_preds, zero_division=0),
        "f1": f1_score(true_labels, true_preds, zero_division=0),
    }


def segment_rows(rows: list[dict]) -> list[dict]:
    """Tách từ cho PhoBERT.

    PhoBERT được huấn luyện trên văn bản đã tách từ ("Nguyễn_Văn_An"), nên bỏ
    bước này sẽ làm lệch phân phối đầu vào. Giữ nguyên nhãn theo từ: tách từ chỉ
    nối các token lại, không chia nhỏ, nên nhãn của token đầu được giữ.
    """
    import py_vncorenlp

    model_dir = os.environ.get("VNCORENLP_DIR", str(Path.home() / ".vncorenlp"))
    Path(model_dir).mkdir(parents=True, exist_ok=True)
    py_vncorenlp.download_model(save_dir=model_dir)
    seg = py_vncorenlp.VnCoreNLP(annotators=["wseg"], save_dir=model_dir)

    out = []
    for row in rows:
        text = " ".join(row["tokens"])
        segmented = seg.word_segment(text)
        joined = " ".join(segmented).split()
        if len(joined) != len(row["tokens"]):
            # Tách từ đổi số token: bỏ câu này thay vì gán nhãn sai.
            continue
        out.append({"tokens": joined, "tags": row["tags"]})
    if len(out) < len(rows) * 0.5:
        raise RuntimeError(
            f"tách từ làm mất {len(rows) - len(out)}/{len(rows)} câu — kiểm tra lại VnCoreNLP"
        )
    return out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--train", required=True, help="JSONL từ `vietpii-gen --bio`")
    ap.add_argument("--dev", required=True)
    ap.add_argument("--out", default="out", help="thư mục mô hình đầu ra")
    ap.add_argument(
        "--base",
        default="vinai/phobert-base",
        help="mô hình nền. KHÔNG dùng phobert-base-v2 (AGPL v3).",
    )
    ap.add_argument("--epochs", type=float, default=3.0)
    ap.add_argument("--lr", type=float, default=3e-5)
    ap.add_argument("--batch", type=int, default=32)
    ap.add_argument("--max-len", type=int, default=256, dest="max_len")
    ap.add_argument(
        "--segment",
        action="store_true",
        help="tách từ bằng VnCoreNLP (cần cho PhoBERT, cần Java)",
    )
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args()

    if "phobert-base-v2" in args.base:
        raise SystemExit(
            "phobert-base-v2 là AGPL v3, không tương thích giấy phép MIT/Apache-2.0 "
            "của vietpii. Dùng vinai/phobert-base hoặc xlm-roberta-base."
        )

    from transformers import (
        AutoConfig,
        AutoModelForTokenClassification,
        AutoTokenizer,
        DataCollatorForTokenClassification,
        Trainer,
        TrainingArguments,
    )

    train_rows = read_jsonl(args.train)
    dev_rows = read_jsonl(args.dev)
    if args.segment:
        train_rows = segment_rows(train_rows)
        dev_rows = segment_rows(dev_rows)

    tokenizer = AutoTokenizer.from_pretrained(args.base)

    # `--base` có thể là một checkpoint NER sẵn có, không chỉ một encoder trần.
    # Checkpoint ấy mang đầu phân loại của BỘ NHÃN CỦA NÓ — thường 9 nhãn
    # PER/LOC/ORG/MISC — còn ta cần 5. Thiếu `ignore_mismatched_sizes` thì
    # `from_pretrained` chết ngay vì lệch kích thước.
    #
    # Nhưng cờ ấy im lặng một cách nguy hiểm: nó nuốt luôn mọi lệch kích thước
    # khác, kể cả do gõ nhầm tên `--base`. Đây đúng là kiểu lỗi mà đầu file đã
    # cảnh báo — không báo gì, chỉ học sai. Nên ta đọc config trước và NÓI RA
    # cái gì sắp bị bỏ, thay vì để transformers bỏ trong im lặng.
    base_labels = getattr(AutoConfig.from_pretrained(args.base), "id2label", None) or {}
    note = describe_discarded_head(base_labels, args.base)
    if note:
        print(note)

    model = AutoModelForTokenClassification.from_pretrained(
        args.base,
        num_labels=len(LABELS),
        id2label=dict(enumerate(LABELS)),
        label2id=LABEL2ID,
        ignore_mismatched_sizes=True,
    )

    trainer = Trainer(
        model=model,
        args=TrainingArguments(
            output_dir=args.out,
            learning_rate=args.lr,
            per_device_train_batch_size=args.batch,
            per_device_eval_batch_size=args.batch * 2,
            num_train_epochs=args.epochs,
            eval_strategy="epoch",
            save_strategy="epoch",
            load_best_model_at_end=True,
            # Recall là chỉ số chính: bỏ sót PII nguy hiểm hơn che nhầm.
            metric_for_best_model="recall",
            greater_is_better=True,
            seed=args.seed,
            logging_steps=100,
            report_to=[],
        ),
        train_dataset=build_dataset(train_rows, tokenizer, args.max_len),
        eval_dataset=build_dataset(dev_rows, tokenizer, args.max_len),
        data_collator=DataCollatorForTokenClassification(tokenizer),
        compute_metrics=compute_metrics,
    )
    trainer.train()
    trainer.save_model(args.out)
    tokenizer.save_pretrained(args.out)

    labels_path = Path(args.out) / "labels.txt"
    labels_path.write_text("\n".join(LABELS) + "\n", encoding="utf-8")
    print(f"đã ghi {labels_path} ({len(LABELS)} nhãn)")
    print(f"bước tiếp theo: python export_onnx.py --model {args.out} --out ../../models/vietpii-ner")


if __name__ == "__main__":
    main()
