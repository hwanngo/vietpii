"""Test binding bằng một server giả trên loopback.

Mọi test ở đây đi qua đúng đường thật — HTTP, phân tích phản hồi, neo đoạn vào
văn bản, hàng rào, rồi ghép vào engine — mà không cần model nào. `Reach` cho
phép loopback, nên 127.0.0.1 là địa chỉ hợp lệ với `LocalModel.loopback`.
"""

import json
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import pytest

from vietpii_llm import Engine, LocalModel, version


class FakeOllama(BaseHTTPRequestHandler):
    """Trả về đúng những gì ta bảo nó trả, để test được cả phản hồi xấu."""

    reply = []
    last_request = None

    def do_POST(self):  # noqa: N802
        n = int(self.headers.get("Content-Length", 0))
        FakeOllama.last_request = json.loads(self.rfile.read(n) or b"{}")
        # Định dạng lõi mong đợi: {"findings": [{"type": ..., "text": ...}]}
        # Viết sai một trong hai khóa thì lõi trả rỗng và MỌI test "model không
        # làm được X" sẽ đậu một cách rỗng nghĩa — đúng cái đã xảy ra khi viết.
        content = json.dumps({"findings": FakeOllama.reply}, ensure_ascii=False)
        body = json.dumps({"message": {"content": content}}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_args):
        pass


@pytest.fixture(scope="module")
def server():
    srv = HTTPServer(("127.0.0.1", 0), FakeOllama)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    yield srv.server_address[1]
    srv.shutdown()


def engine_for(port, **kw):
    return Engine(LocalModel.loopback("127.0.0.1", port, "fake-model"), **kw)


def test_version_is_reported():
    assert version()


# Chọn một đoạn luật THẬT SỰ bỏ sót, nếu không test chẳng chứng minh được gì:
# lần đầu tôi dùng "Lư Thị Mẩy", mà từ điển họ/tên bắt được nó bằng
# `person-rules` ở điểm 0,75, nên kết quả của luật thắng ở bước khử chồng lấn và
# `recognizer` không bao giờ là "llm". Tên Ê Đê/Gia Rai thì không có trong từ
# điển — đúng khoảng trống mà một nguồn mô hình sinh ra để bù.
MISSED_BY_RULES = "Tôi là Kso Hlum, ở buôn Đắk Tuar"


def test_rules_alone_really_do_miss_this(server):
    FakeOllama.reply = []
    assert engine_for(server).analyze(MISSED_BY_RULES) == []


def test_model_finds_what_rules_miss(server):
    FakeOllama.reply = [{"type": "PERSON", "text": "Kso Hlum"}]
    e = engine_for(server)
    found = e.analyze(MISSED_BY_RULES)

    assert [f.entity for f in found] == ["PERSON"]
    assert found[0].text == "Kso Hlum"
    assert found[0].recognizer == "llm"


def test_model_cannot_fabricate_a_span(server):
    # Đoạn model trả về không có trong văn bản thì bị bỏ, không được bịa ra.
    FakeOllama.reply = [{"type": "PERSON", "text": "Nguyễn Văn Không Tồn Tại"}]
    e = engine_for(server)
    assert e.analyze("Hôm nay trời đẹp.") == []


def test_model_cannot_relabel_to_an_entity_not_asked_for(server):
    FakeOllama.reply = [{"type": "NATIONAL_ID", "text": "trời đẹp"}]
    e = engine_for(server)
    found = e.analyze("Hôm nay trời đẹp.")
    assert all(f.entity != "NATIONAL_ID" for f in found)


def test_model_cannot_suppress_rule_results(server):
    # Mô hình đe dọa: engine chỉ THÊM. Dù model trả rỗng, luật vẫn bắt được số.
    FakeOllama.reply = []
    e = engine_for(server)
    found = e.analyze("SĐT 0912345678")
    assert [f.entity for f in found] == ["PHONE"]
    assert found[0].recognizer != "llm"


def test_offsets_are_byte_and_char(server):
    FakeOllama.reply = [{"type": "PERSON", "text": "Lư Thị Mẩy"}]
    text = "Chị Lư Thị Mẩy gọi 0912345678"
    e = engine_for(server)
    person = next(f for f in e.analyze(text) if f.entity == "PERSON")

    # Python cắt theo ký tự, nên char_start/char_end mới là cặp dùng được.
    assert text[person.char_start : person.char_end] == "Lư Thị Mẩy"
    # Và offset byte KHÁC, vì chữ có dấu chiếm nhiều byte.
    assert person.start != person.char_start


def test_redact_and_restore(server):
    FakeOllama.reply = [{"type": "PERSON", "text": "Lư Thị Mẩy"}]
    text = "Chị Lư Thị Mẩy gọi 0912345678"
    e = engine_for(server)
    r = e.redact(text)

    assert "<PERSON_1>" in r.text
    assert "<PHONE_1>" in r.text
    assert r.restore() == text
    assert r.restores_exactly()


def test_restore_in_model_answer(server):
    FakeOllama.reply = []
    e = engine_for(server)
    r = e.redact("Gọi 0912345678")
    assert r.restore_in("Đã gọi <PHONE_1> rồi.") == "Đã gọi 0912345678 rồi."


def test_public_address_is_refused():
    # Hàng rào ở tầng địa chỉ IP: gói này không gửi PII ra Internet được.
    with pytest.raises(ValueError):
        LocalModel.loopback("8.8.8.8", 443, "m")
    with pytest.raises(ValueError):
        LocalModel.private_network("8.8.8.8", 443, "m")


def test_unknown_api_is_refused():
    with pytest.raises(ValueError):
        LocalModel.loopback("127.0.0.1", 1234, "m", api="gpt")


def test_entities_option_is_passed_to_the_model(server):
    FakeOllama.reply = []
    e = engine_for(server)
    e.analyze("xin chào")
    # Prompt phải nhắc tới thực thể được hỏi, nếu không model không biết tìm gì.
    sent = json.dumps(FakeOllama.last_request, ensure_ascii=False)
    assert "PERSON" in sent


def test_hash_requires_a_key(server):
    FakeOllama.reply = []
    e = engine_for(server)
    with pytest.raises(ValueError):
        e.redact("SĐT 0912345678", operator="hash")


def test_an_empty_key_is_rejected(server):
    FakeOllama.reply = []
    for op in ("hash", "pseudonymize"):
        with pytest.raises(ValueError, match="key"):
            engine_for(server).redact("SĐT 0912345678", operator=op, key=b"")


def test_a_failed_call_can_be_seen(server):
    FakeOllama.reply = []
    e = engine_for(server)
    e.analyze("SĐT 0912345678")
    assert e.last_error() is None

    # Cổng 1 không ai nghe: luật vẫn chạy, và lý do hỏng phải lấy ra được.
    e = engine_for(1)
    assert [f.entity for f in e.analyze("SĐT 0912345678")] == ["PHONE"]
    assert e.last_error()


def test_engine_entities_default_set(server):
    # Bộ che mặc định của `vietpii`. Thêm một thực thể vào bộ ấy thì sửa cả con
    # số ở đây — đúng chỗ này đã làm đỏ CI khi `GEO_LOCATION` được thêm.
    e = engine_for(server)
    assert len(e.entities()) == 18
