#!/usr/bin/env python3
"""So vietpii với Presidio trên cùng một bộ dữ liệu, cùng một cách tính điểm.

    # 1. sinh bộ test (cùng seed thì cùng dữ liệu, ai chạy lại cũng ra số ấy)
    cargo run --release -p vietpii-gen -- -n 5000 --seed 42 -o /tmp/test.jsonl

    # 2. so
    pip install presidio-analyzer 'vietpii'
    python bench/compare_presidio.py --data /tmp/test.jsonl --md bench/comparison.md

Ba cấu hình được so:

``presidio``
    Presidio với bộ recognizer mặc định, ngôn ngữ ``en``. Đây là điều người ta
    nhận được khi dùng Presidio cho văn bản tiếng Việt mà không làm gì thêm.
``presidio+regex``
    Presidio cộng thêm vài ``PatternRecognizer`` viết tay cho số Việt Nam — mức
    công sức mà một đội kỹ thuật bỏ ra trong một buổi chiều.
``vietpii``
    Thư viện này, chế độ chỉ-luật.

Cách tính điểm **giống hệt** ``vietpii-eval``: khớp chặt là trùng cả nhãn lẫn
khoảng ký tự; khớp phần là có giao nhau. Recall để trước vì bỏ sót PII nguy hiểm
hơn che nhầm.

Những điều phải nói rõ khi trích dẫn bảng này:

* Dữ liệu là **tổng hợp**, dễ hơn dữ liệu thật. Mọi con số đều cao hơn thực tế.
* Dữ liệu do chính bộ sinh của vietpii tạo ra, nên hợp với giả định của vietpii hơn.
  Đây là thiên lệch có thật và không khử được bằng cách chạy lại.
* Presidio mặc định **không được thiết kế** cho tiếng Việt. Điểm thấp của nó nói
  lên điều đó, không nói rằng Presidio là công cụ kém.
"""

from __future__ import annotations

import argparse
import json
import re
import time
from collections import defaultdict
from dataclasses import dataclass, field

#: Nhãn vietpii -> tên Presidio, để so được hai bên.
TO_PRESIDIO = {
    "PHONE": "PHONE_NUMBER",
    "EMAIL": "EMAIL_ADDRESS",
    "IP_ADDRESS": "IP_ADDRESS",
    "BANK_CARD": "CREDIT_CARD",
    "PERSON": "PERSON",
    "URL": "URL",
    "ADDRESS": "LOCATION",
}

#: Regex "một buổi chiều": thứ một đội kỹ thuật sẽ viết nhanh cho số Việt Nam.
VN_PATTERNS = [
    ("NATIONAL_ID", r"\b\d{12}\b", 0.6),
    ("OLD_ID_CARD", r"\b\d{9}\b", 0.4),
    ("PHONE_NUMBER", r"\b(?:\+?84|0)\d{9,10}\b", 0.7),
    ("LICENSE_PLATE", r"\b\d{2}[A-Z]{1,2}-?\d{3}\.?\d{2}\b", 0.6),
    ("BANK_ACCOUNT", r"\b\d{8,16}\b", 0.3),
]


@dataclass
class Counts:
    tp: int = 0
    fp: int = 0
    fn_: int = 0

    @property
    def precision(self) -> float:
        d = self.tp + self.fp
        return self.tp / d if d else 0.0

    @property
    def recall(self) -> float:
        d = self.tp + self.fn_
        return self.tp / d if d else 0.0

    @property
    def f1(self) -> float:
        p, r = self.precision, self.recall
        return 2 * p * r / (p + r) if p + r else 0.0


@dataclass
class Score:
    strict: Counts = field(default_factory=Counts)
    partial: Counts = field(default_factory=Counts)
    seconds: float = 0.0
    chars: int = 0


#: Những thực thể có đối ứng ở **cả hai phía**, tức bề mặt so sánh công bằng.
#:
#: Không phải cả bộ che mặc định của vietpii — đây là 12 trong 18 loại. Hai lý do
#: loại, khác nhau:
#:
#: * `URL` và `COMPANY_TAX_ID` được vietpii xếp là *không phải dữ liệu cá nhân* nên
#:   engine mặc định không báo ra, trong khi bộ sinh vẫn gắn nhãn. Để nguyên thì
#:   bảng ghi recall 0.000 cho **vietpii** và nói sai sự thật.
#: * `DRIVER_LICENSE`, `DATE_OF_BIRTH`, `DEVICE_ID`, `SOCIAL_INSURANCE`,
#:   `HEALTH_INSURANCE`, `GEO_LOCATION` không có bộ nhận nào tương ứng ở Presidio.
#:   Để nguyên thì bảng ghi recall 0.000 cho **Presidio** ở những loại giấy tờ nó
#:   chưa bao giờ nhận làm — đọc thành lời chê, chứ không phải một phép đo.
DEFAULT_SET = {
    "NATIONAL_ID", "PERSONAL_TAX_ID", "OLD_ID_CARD", "PASSPORT", "PHONE",
    "EMAIL", "IP_ADDRESS", "BANK_CARD", "BANK_ACCOUNT", "LICENSE_PLATE",
    "PERSON", "ADDRESS",
}


def char_spans(text: str, spans: list[dict]) -> list[tuple[str, int, int]]:
    """Span vàng của vietpii-gen tính theo **byte**; đổi sang ký tự để so với Presidio."""
    b2c, n = {}, 0
    for i, ch in enumerate(text):
        b2c[n] = i
        n += len(ch.encode("utf-8"))
    b2c[n] = len(text)
    out = []
    for s in spans:
        if s["entity"] not in DEFAULT_SET:
            continue
        a, b = b2c.get(s["start"]), b2c.get(s["end"])
        if a is None or b is None:
            continue
        out.append((TO_PRESIDIO.get(s["entity"], s["entity"]), a, b))
    return out


def score_one(gold, pred, acc: dict[str, Score]) -> None:
    """Chấm một mẫu. Giống `vietpii-eval`: hai lượt độc lập, chặt và phần."""
    # --- khớp chặt ---
    remaining = list(pred)
    for label, a, b in gold:
        hit = next((p for p in remaining if p == (label, a, b)), None)
        if hit:
            remaining.remove(hit)
            acc[label].strict.tp += 1
        else:
            acc[label].strict.fn_ += 1
    for label, _, _ in remaining:
        acc[label].strict.fp += 1

    # --- khớp phần: giao nhau là đủ ---
    remaining = list(pred)
    for label, a, b in gold:
        best, best_ov = None, 0
        for p in remaining:
            if p[0] != label:
                continue
            ov = min(b, p[2]) - max(a, p[1])
            if ov > best_ov:
                best, best_ov = p, ov
        if best:
            remaining.remove(best)
            acc[label].partial.tp += 1
        else:
            acc[label].partial.fn_ += 1
    for label, _, _ in remaining:
        acc[label].partial.fp += 1


def run_vietpii(rows):
    import vietpii

    engine = vietpii.Engine()
    acc = defaultdict(Score)
    t0 = time.perf_counter()
    preds = [engine.analyze(r["text"]) for r in rows]
    elapsed = time.perf_counter() - t0
    for row, found in zip(rows, preds):
        pred = [
            (TO_PRESIDIO.get(f.entity, f.entity), f.char_start, f.char_end)
            for f in found
            if f.entity in DEFAULT_SET
        ]
        score_one(char_spans(row["text"], row["spans"]), pred, acc)
    return acc, elapsed


def _presidio_analyzer(extra_recognizers=()):
    from presidio_analyzer import AnalyzerEngine

    analyzer = AnalyzerEngine()
    for rec in extra_recognizers:
        analyzer.registry.add_recognizer(rec)
    return analyzer


def run_presidio(rows, with_vn_regex: bool):
    from presidio_analyzer import Pattern, PatternRecognizer

    extra = []
    if with_vn_regex:
        for name, rx, score in VN_PATTERNS:
            extra.append(
                PatternRecognizer(
                    supported_entity=name,
                    patterns=[Pattern(name=name.lower(), regex=rx, score=score)],
                    supported_language="en",
                )
            )
    analyzer = _presidio_analyzer(extra)

    acc = defaultdict(Score)
    t0 = time.perf_counter()
    preds = [analyzer.analyze(text=r["text"], language="en") for r in rows]
    elapsed = time.perf_counter() - t0
    for row, found in zip(rows, preds):
        pred = [(r.entity_type, r.start, r.end) for r in found]
        score_one(char_spans(row["text"], row["spans"]), pred, acc)
    return acc, elapsed


def totals(acc) -> Counts:
    out = Counts()
    for s in acc.values():
        out.tp += s.strict.tp
        out.fp += s.strict.fp
        out.fn_ += s.strict.fn_
    return out


def markdown(results: dict, rows) -> str:
    chars = sum(len(r["text"]) for r in rows)
    labels = sorted({k for acc, _ in results.values() for k in acc})
    names = list(results)

    out = [
        "# vietpii so với Presidio",
        "",
        f"{len(rows)} mẫu tổng hợp · {chars:,} ký tự · khớp chặt (trùng cả nhãn lẫn khoảng).",
        "",
        "## Tổng hợp",
        "",
        "| Cấu hình | Precision | **Recall** | F1 | Thời gian |",
        "|---|---:|---:|---:|---:|",
    ]
    for name, (acc, secs) in results.items():
        t = totals(acc)
        out.append(
            f"| {name} | {t.precision:.3f} | **{t.recall:.3f}** | {t.f1:.3f} | {secs:.1f}s |"
        )

    def support(label: str) -> int:
        """Số thực thể vàng — giống nhau ở mọi cấu hình, nên lấy ở đâu cũng được."""
        acc = results[names[0]][0]
        c = acc[label].strict
        return c.tp + c.fn_

    real = [l for l in labels if support(l) > 0]
    spurious = [l for l in labels if support(l) == 0]

    out += ["", "## Recall theo từng thực thể", "",
            "| Thực thể | Vàng | " + " | ".join(names) + " |",
            "|---|---:" + "|---:" * len(names) + "|"]
    for label in real:
        cells = []
        for name in names:
            acc = results[name][0]
            cells.append(f"{acc[label].strict.recall:.3f}" if label in acc else "—")
        out.append(f"| {label} | {support(label)} | " + " | ".join(cells) + " |")

    if spurious:
        out += [
            "",
            "### Nhãn chỉ xuất hiện ở phía dự đoán",
            "",
            "Không có thực thể vàng nào mang những nhãn này: mọi kết quả ở đây đều là",
            "báo thừa. Đó là phần lớn lý do precision của Presidio thấp — nó nhận ra",
            "các loại giấy tờ của Mỹ/Anh trong những dãy số Việt Nam.",
            "",
            "| Nhãn | " + " | ".join(f"{n} (số lần báo thừa)" for n in names) + " |",
            "|---" * (len(names) + 1) + "|",
        ]
        for label in spurious:
            cells = []
            for name in names:
                acc = results[name][0]
                cells.append(str(acc[label].strict.fp) if label in acc else "—")
            out.append(f"| {label} | " + " | ".join(cells) + " |")

    out += [
        "",
        "## Đọc bảng này thế nào",
        "",
        "- Dữ liệu là **tổng hợp**, dễ hơn dữ liệu thật: mọi con số đều cao hơn thực tế.",
        "- Dữ liệu do bộ sinh của vietpii tạo ra, nên hợp với giả định của vietpii hơn.",
        "  Đây là thiên lệch có thật, không khử được bằng cách chạy lại.",
        "- Presidio mặc định không được thiết kế cho tiếng Việt. Điểm thấp nói lên",
        "  điều đó, không nói rằng Presidio là công cụ kém.",
        "- Recall là chỉ số chính: bỏ sót PII nguy hiểm hơn che nhầm.",
        "- Chỉ so trên bộ thực thể vietpii che theo mặc định; `URL` và `COMPANY_TAX_ID`",
        "  bị loại vì vietpii xếp chúng là *không phải dữ liệu cá nhân*.",
        "",
        "Tái lập:",
        "",
        "```bash",
        "cargo run --release -p vietpii-gen -- -n 5000 --seed 42 -o /tmp/test.jsonl",
        f"python bench/compare_presidio.py --data /tmp/test.jsonl --limit {len(rows)} \\",
        "    --md bench/comparison.md",
        "```",
    ]
    return "\n".join(out) + "\n"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--data", required=True, help="JSONL từ vietpii-gen")
    ap.add_argument("--limit", type=int, default=0, help="chỉ lấy N mẫu đầu")
    ap.add_argument("--md", help="ghi bảng Markdown ra file")
    ap.add_argument("--skip-presidio", action="store_true")
    args = ap.parse_args()

    rows = []
    with open(args.data, encoding="utf-8") as fh:
        for line in fh:
            if line.strip():
                rows.append(json.loads(line))
            if args.limit and len(rows) >= args.limit:
                break
    print(f"{len(rows)} mẫu")

    results = {}
    print("chạy vietpii...")
    results["vietpii"] = run_vietpii(rows)
    if not args.skip_presidio:
        print("chạy presidio (mặc định)...")
        results["presidio"] = run_presidio(rows, with_vn_regex=False)
        print("chạy presidio + regex Việt Nam...")
        results["presidio+regex"] = run_presidio(rows, with_vn_regex=True)

    # Thứ tự cột: đi từ nền tảng tới thư viện này.
    ordered = {k: results[k] for k in ["presidio", "presidio+regex", "vietpii"] if k in results}
    md = markdown(ordered, rows)
    print()
    print(md)
    if args.md:
        with open(args.md, "w", encoding="utf-8") as fh:
            fh.write(md)
        print(f"đã ghi {args.md}")


if __name__ == "__main__":
    main()
