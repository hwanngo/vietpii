"""Test cho binding Python.

Chạy: ``maturin develop && pytest crates/vietpii-py/tests``
"""

import json
import re

import pytest

import vietpii


def test_version_and_threshold_are_exposed():
    # Chỉ phần lõi mới phải là X.Y.Z. Đuôi prerelease (`-rc.1`) và build
    # (`+abc`) là hợp lệ theo SemVer, và bản `0.1.0-rc.1` đã làm đỏ chỗ này khi
    # nó còn đếm dấu chấm trên cả chuỗi.
    core = re.split(r"[-+]", vietpii.__version__, maxsplit=1)[0]
    assert core.count(".") == 2, vietpii.__version__
    assert all(p.isdigit() for p in core.split(".")), vietpii.__version__
    assert 0.0 < vietpii.DEFAULT_THRESHOLD < 1.0


def test_analyze_finds_the_obvious_things():
    text = "Anh Nguyễn Văn An, CCCD 001199012345, SĐT 0912345678, an@vd.vn"
    labels = [f.entity for f in vietpii.analyze(text)]
    assert "PERSON" in labels
    assert "NATIONAL_ID" in labels
    assert "PHONE" in labels
    assert "EMAIL" in labels


def test_char_offsets_slice_python_strings_correctly():
    """Đây là cái bẫy lớn nhất của binding: lõi Rust đếm byte, Python đếm ký tự."""
    text = "Kính gửi anh Nguyễn Văn An, số 0912345678"
    for f in vietpii.analyze(text):
        assert text[f.char_start : f.char_end] == f.text, f
        # Offset byte phải cắt đúng trên dạng bytes.
        assert text.encode()[f.start : f.end].decode() == f.text, f
    # Và hai cặp phải khác nhau, nếu không thì test này vô nghĩa.
    first = vietpii.analyze(text)[0]
    assert first.start != first.char_start


def test_span_helpers():
    f = vietpii.analyze("SĐT 0912345678")[0]
    assert f.span() == (f.start, f.end)
    assert f.char_span() == (f.char_start, f.char_end)


def test_redact_round_trip():
    text = "Anh Nguyễn Văn An gọi 0912345678, Nguyễn Văn An đã xác nhận"
    r = vietpii.redact(text)
    assert "<PERSON_1>" in r.text
    assert r.text.count("<PERSON_1>") == 2, "cùng một người phải cùng bí danh"
    assert r.restore() == text
    assert r.is_fully_reversible()
    assert r.is_byte_exact()


def test_redact_in_llm_answer():
    r = vietpii.redact("Khách Trần Thị Mai, SĐT 0987654321")
    answer = "Đã gọi cho <PERSON_1> ở số <PHONE_1>."
    out = r.restore_in(answer)
    assert "Trần Thị Mai" in out
    assert "0987654321" in out


@pytest.mark.parametrize(
    "operator,kwargs",
    [
        ("label", {}),
        ("remove", {}),
        ("mask", {"keep_last": 4}),
        ("hash", {"key": b"khoa"}),
        ("pseudonymize", {}),
    ],
)
def test_every_operator_runs(operator, kwargs):
    r = vietpii.redact("SĐT 0912345678", operator=operator, **kwargs)
    assert "0912345678" not in r.text


def test_hash_needs_a_key():
    with pytest.raises(ValueError):
        vietpii.redact("SĐT 0912345678", operator="hash")


def test_unknown_operator_is_rejected():
    with pytest.raises(ValueError):
        vietpii.redact("x", operator="khong-ton-tai")


def test_mapping_entries_have_the_documented_shape():
    r = vietpii.redact("SĐT 0912345678")
    assert r.mapping
    m = r.mapping[0]
    assert set(m) == {"placeholder", "original", "start", "end", "entity", "restorable"}
    assert m["entity"] == "PHONE"
    assert m["original"] == "0912345678"


def test_engine_entity_filter():
    engine = vietpii.Engine(entities=["PHONE"])
    assert engine.entities() == ["PHONE"]
    labels = {f.entity for f in engine.analyze("Anh An, SĐT 0912345678, an@vd.vn")}
    assert labels == {"PHONE"}


def test_engine_rejects_unknown_entity():
    with pytest.raises(ValueError):
        vietpii.Engine(entities=["KHONG_CO_THUC_THE_NAY"])


def test_allow_list_protects_hotline():
    engine = vietpii.Engine(allow_list=["19001234"])
    labels = [f.text for f in engine.analyze("Hotline 19001234, khách 0912345678")]
    assert labels == ["0912345678"]


def test_threshold_is_monotonic():
    text = "Mã 099070341886 và số 0912345678"
    assert len(vietpii.Engine(threshold=0.2).analyze(text)) >= len(
        vietpii.Engine(threshold=0.9).analyze(text)
    )


def test_batch_matches_single():
    texts = ["SĐT 0912345678", "CCCD 001199012345", "không có gì"]
    engine = vietpii.Engine()
    batch = engine.analyze_batch(texts)
    assert len(batch) == 3
    for t, got in zip(texts, batch):
        assert [f.entity for f in got] == [f.entity for f in engine.analyze(t)]


def test_describe_entities_shape():
    rows = vietpii.describe_entities()
    assert len(rows) >= 12
    row = rows[0]
    assert set(row) == {"label", "description", "sensitivity", "in_default_set"}
    assert row["sensitivity"] in {"sensitive", "basic", "not_personal"}
    assert "COMPANY_TAX_ID" in {r["label"] for r in rows}


def test_entity_labels_helper():
    assert "COMPANY_TAX_ID" in vietpii.entity_labels()
    assert "COMPANY_TAX_ID" not in vietpii.entity_labels(default_only=True)


def test_redact_jsonl(tmp_path):
    src = tmp_path / "in.jsonl"
    dst = tmp_path / "out.jsonl"
    src.write_text(
        '{"id":1,"text":"SĐT 0912345678","keep":true}\n'
        '{"id":2,"text":"anh \\"An\\" ở 0987654321"}\n'
        "khong-phai-json\n",
        encoding="utf-8",
    )
    # Dòng không che được thì báo lỗi, và không để lại đầu ra dở dang.
    with pytest.raises(ValueError, match="line 3"):
        vietpii.redact_jsonl(str(src), str(dst), field="text")
    assert not dst.exists()

    n = vietpii.redact_jsonl(str(src), str(dst), field="text", strict=False)
    assert n == 2
    out = dst.read_text(encoding="utf-8").splitlines()
    assert "0912345678" not in out[0]
    assert '"keep":true' in out[0], "các trường khác phải giữ nguyên"
    assert "0987654321" not in out[1]
    assert out[2] == "khong-phai-json", "dòng không phân tích được thì giữ nguyên"


def test_redact_jsonl_finds_the_real_field(tmp_path):
    src, dst = tmp_path / "in.jsonl", tmp_path / "out.jsonl"
    src.write_text(
        '{"type":"text","text":"SĐT 0912345678"}\n'
        '{"meta":{"text":"hi"},"text":"SĐT 0912345678"}\n'
        '{"text":"s","te\\u0078t":"SĐT 0912345678 \\ud83d\\ude00 \\b\\f"}\n',
        encoding="utf-8",
    )
    assert vietpii.redact_jsonl(str(src), str(dst)) == 3
    out = dst.read_text(encoding="utf-8")
    assert "0912345678" not in out
    assert json.loads(out.splitlines()[2])["text"] == "SĐT <PHONE_1> 😀 \b\f"


def test_an_empty_key_is_rejected():
    for op in ("hash", "pseudonymize"):
        with pytest.raises(ValueError, match="key"):
            vietpii.redact("SĐT 0912345678", operator=op, key=b"")


def test_anonymizer_is_safe_across_threads():
    import sys
    from concurrent.futures import ThreadPoolExecutor

    from vietpii.langchain import Anonymizer

    interval = sys.getswitchinterval()
    sys.setswitchinterval(1e-6)
    try:
        for n in range(100):
            anon = Anonymizer()
            texts = [f"SĐT 09{10_000_000 + n * 100 + i}" for i in range(16)]
            with ThreadPoolExecutor(16) as pool:
                hidden = list(pool.map(anon.anonymize, texts))
            assert [anon.deanonymize(t) for t in hidden] == texts
    finally:
        sys.setswitchinterval(interval)


def test_empty_and_odd_inputs():
    for text in ["", " ", "\n", "🙂", "0", "+84"]:
        assert vietpii.analyze(text) == [] or all(
            f.char_end <= len(text) for f in vietpii.analyze(text)
        )
        assert vietpii.redact(text).restore() == text


def test_langchain_anonymizer():
    from vietpii.langchain import Anonymizer

    anon = Anonymizer()
    safe = anon.anonymize("Anh Nguyễn Văn An, SĐT 0912345678")
    assert "Nguyễn Văn An" not in safe
    assert anon.deanonymize(safe) == "Anh Nguyễn Văn An, SĐT 0912345678"
    # Bí danh giữ qua các lượt gọi.
    safe2 = anon.anonymize("Nguyễn Văn An gọi lại")
    assert "<PERSON_1>" in safe2
    anon.reset()
    assert anon.mapping == {}


def test_presidio_name_mapping_without_presidio_installed():
    from vietpii.presidio import ENTITY_MAP, presidio_name, supported_entities

    assert presidio_name("PHONE") == "PHONE_NUMBER"
    assert presidio_name("NATIONAL_ID") == "NATIONAL_ID"
    names = supported_entities()
    assert "PHONE_NUMBER" in names
    assert "NATIONAL_ID" in names
    assert all(v for v in ENTITY_MAP.values())


presidio = pytest.importorskip("presidio_analyzer", reason="presidio-analyzer chưa cài")


def test_presidio_recognizer_offsets_are_character_based():
    """Presidio cắt chuỗi theo ký tự: nếu trả về offset byte thì span sẽ lệch."""
    from vietpii.presidio import VietPiiRecognizer

    text = "Anh Nguyễn Văn An, CCCD 001199012345, SĐT 0912345678"
    results = VietPiiRecognizer().analyze(text, entities=None)
    assert results
    for r in results:
        # Đây là phép kiểm quyết định: cắt theo offset Presidio phải ra đúng giá trị.
        assert text[r.start : r.end].strip() == text[r.start : r.end]
        assert len(text[r.start : r.end]) > 0
    found = {text[r.start : r.end] for r in results}
    assert "Nguyễn Văn An" in found
    assert "001199012345" in found
    assert "0912345678" in found


def test_presidio_entity_names_are_translated():
    from vietpii.presidio import VietPiiRecognizer

    rec = VietPiiRecognizer()
    assert "PHONE_NUMBER" in rec.supported_entities
    assert "NATIONAL_ID" in rec.supported_entities
    assert "PHONE" not in rec.supported_entities, "phải dùng tên của Presidio"
    names = {r.entity_type for r in rec.analyze("SĐT 0912345678", entities=None)}
    assert names == {"PHONE_NUMBER"}


def test_presidio_entity_filter_is_honoured():
    from vietpii.presidio import VietPiiRecognizer

    rec = VietPiiRecognizer()
    text = "Anh An, SĐT 0912345678, an@vd.vn"
    only = rec.analyze(text, entities=["EMAIL_ADDRESS"])
    assert {r.entity_type for r in only} == {"EMAIL_ADDRESS"}


def test_presidio_analyzer_engine_end_to_end():
    from presidio_analyzer.nlp_engine import NlpEngineProvider

    from vietpii.presidio import build_analyzer

    try:
        nlp = NlpEngineProvider(
            nlp_configuration={
                "nlp_engine_name": "spacy",
                "models": [{"lang_code": "vi", "model_name": "en_core_web_lg"}],
            }
        ).create_engine()
    except Exception as exc:  # pragma: no cover - thiếu model spaCy
        pytest.skip(f"không dựng được NlpEngine: {exc}")

    analyzer = build_analyzer(language="vi", nlp_engine=nlp)
    text = "CCCD 001199012345, biển số 30A-123.45"
    results = analyzer.analyze(text=text, language="vi")
    labels = {r.entity_type for r in results}
    assert "NATIONAL_ID" in labels
    assert "LICENSE_PLATE" in labels


def test_anonymizer_keeps_people_apart_between_calls():
    from vietpii.langchain import Anonymizer

    for key in (None, b"khoa"):
        anon = Anonymizer(key=key)
        first = anon.anonymize("Anh Nguyễn Văn An gọi 0912345678")
        second = anon.anonymize("Chị Trần Thị Bình và anh Nguyễn Văn An, 0912 345 678")
        assert anon.deanonymize(first) == "Anh Nguyễn Văn An gọi 0912345678"
        assert anon.deanonymize(second) == (
            "Chị Trần Thị Bình và anh Nguyễn Văn An, 0912345678"
        )
        # Cùng người, cùng số thì cùng nhãn ở cả hai lượt.
        assert first.split()[1] in second
        assert first.split()[-1] in second


def test_anonymizer_numbers_labels_and_leaves_existing_ones_alone():
    from vietpii.langchain import Anonymizer

    anon = Anonymizer()
    text = "Mẫu <PERSON_1> gửi anh Nguyễn Văn An"
    assert anon.anonymize(text) == "Mẫu <PERSON_1> gửi anh <PERSON_2>"
    assert anon.deanonymize(anon.anonymize(text)) == text


def test_anonymizer_reads_chat_messages():
    from vietpii.langchain import Anonymizer

    class Message:
        content = "Đã gọi <PERSON_1>."

    anon = Anonymizer()
    anon.anonymize("Anh Nguyễn Văn An")
    assert anon.deanonymize(Message()) == "Đã gọi Nguyễn Văn An."
