"""Test cho phần dễ sai âm thầm nhất của pipeline huấn luyện: gióng nhãn.

Chạy được mà không cần torch/transformers — chỉ dùng hàm thuần.

    pytest python/ner-train/test_train.py
"""

import json
import tempfile
from pathlib import Path

from train import IGNORE, LABEL2ID, LABELS, align_labels, normalize_tag, read_jsonl


def test_label_set_shape():
    assert LABELS[0] == "O"
    assert "B-PERSON" in LABELS and "I-ADDRESS" in LABELS
    # Thứ tự phải ổn định: labels.txt ghi theo đúng thứ tự này và lõi Rust
    # tra nhãn theo chỉ số.
    assert LABELS == ["O", "B-PERSON", "I-PERSON", "B-ADDRESS", "I-ADDRESS"]
    assert LABEL2ID["O"] == 0


def test_tags_outside_the_model_label_set_become_outside():
    # vietpii-gen gán nhãn cho cả 12 thực thể; mô hình chỉ học 2.
    assert normalize_tag("B-PHONE") == "O"
    assert normalize_tag("I-NATIONAL_ID") == "O"
    assert normalize_tag("B-PERSON") == "B-PERSON"
    assert normalize_tag("I-ADDRESS") == "I-ADDRESS"
    assert normalize_tag("O") == "O"
    assert normalize_tag("rac") == "O"


def test_only_the_first_subword_carries_the_label():
    tags = ["O", "B-PERSON", "I-PERSON"]
    # "An" tách thành 2 subword, "Nguyễn" thành 3.
    word_ids = [None, 0, 1, 1, 1, 2, 2, None]
    got = align_labels(tags, word_ids)
    assert got == [
        IGNORE,
        LABEL2ID["O"],
        LABEL2ID["B-PERSON"],
        IGNORE,
        IGNORE,
        LABEL2ID["I-PERSON"],
        IGNORE,
        IGNORE,
    ]


def test_special_tokens_are_ignored():
    got = align_labels(["B-PERSON"], [None, 0, None, None])
    assert got[0] == IGNORE and got[2] == IGNORE and got[3] == IGNORE
    assert got[1] == LABEL2ID["B-PERSON"]


def test_length_matches_word_ids():
    word_ids = [None] + list(range(5)) + [None]
    tags = ["O"] * 5
    assert len(align_labels(tags, word_ids)) == len(word_ids)


def test_empty_sequence():
    assert align_labels([], [None, None]) == [IGNORE, IGNORE]


def _write(rows) -> str:
    fh = tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False, encoding="utf-8")
    for r in rows:
        fh.write(json.dumps(r, ensure_ascii=False) + "\n")
    fh.close()
    return fh.name


def test_reads_the_field_name_vietpii_gen_actually_writes():
    """`vietpii-gen --bio` ghi `labels`, không phải `tags`."""
    path = _write([{"tokens": ["Anh", "An"], "labels": ["O", "B-PERSON"]}])
    rows = read_jsonl(path)
    assert rows == [{"tokens": ["Anh", "An"], "tags": ["O", "B-PERSON"]}]
    Path(path).unlink()


def test_tags_is_accepted_as_an_alias():
    path = _write([{"tokens": ["An"], "tags": ["B-PERSON"]}])
    assert read_jsonl(path)[0]["tags"] == ["B-PERSON"]
    Path(path).unlink()


def test_length_mismatch_is_reported_with_the_line_number():
    path = _write([
        {"tokens": ["a"], "labels": ["O"]},
        {"tokens": ["a", "b"], "labels": ["O"]},
    ])
    try:
        read_jsonl(path)
    except ValueError as exc:
        assert ":2:" in str(exc), exc
    else:
        raise AssertionError("phải báo lỗi")
    Path(path).unlink()


def test_missing_labels_is_reported():
    path = _write([{"tokens": ["a"]}])
    try:
        read_jsonl(path)
    except ValueError as exc:
        assert "vietpii-gen --bio" in str(exc)
    else:
        raise AssertionError("phải báo lỗi")
    Path(path).unlink()
