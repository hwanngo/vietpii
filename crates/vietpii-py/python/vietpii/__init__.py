"""Phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng Việt.

    >>> import vietpii
    >>> [f.entity for f in vietpii.analyze("Anh Nguyễn Văn An, SĐT 0912345678")]
    ['PERSON', 'PHONE']
    >>> vietpii.redact("SĐT 0912345678").text
    'SĐT <PHONE_1>'

Offset: mỗi ``Finding`` mang **hai** cặp offset. ``start``/``end`` tính theo byte
UTF-8 (như lõi Rust), ``char_start``/``char_end`` tính theo ký tự. Để cắt chuỗi
Python hãy dùng cặp ký tự::

    >>> text = "Anh Nguyễn Văn An gọi"
    >>> f = vietpii.analyze(text)[0]
    >>> text[f.char_start:f.char_end]
    'Nguyễn Văn An'

Công cụ kỹ thuật, KHÔNG phải tư vấn pháp lý: dùng vietpii không tự làm hệ thống
của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.
"""

from __future__ import annotations

from ._vietpii import (
    DEFAULT_THRESHOLD,
    Engine,
    Finding,
    Redaction,
    __version__,
    analyze,
    describe_entities,
    redact_jsonl,
)

__all__ = [
    "DEFAULT_THRESHOLD",
    "Engine",
    "Finding",
    "Redaction",
    "__version__",
    "analyze",
    "describe_entities",
    "redact",
    "redact_jsonl",
    "entity_labels",
]

_DEFAULT: Engine | None = None


def _default_engine() -> Engine:
    """Engine mặc định, dựng một lần rồi dùng lại.

    Dựng engine mất khoảng 0,3 µs nhưng các bảng tra cứu thì nạp một lần; giữ
    lại một thực thể dùng chung tránh việc một vòng lặp Python dựng lại liên tục.
    """
    global _DEFAULT
    if _DEFAULT is None:
        _DEFAULT = Engine()
    return _DEFAULT


def redact(text: str, operator: str = "pseudonymize", **kwargs) -> Redaction:
    """Che PII bằng engine mặc định.

    ``operator``: ``label``, ``remove``, ``mask``, ``hash`` hoặc ``pseudonymize``.
    ``pseudonymize`` cho bí danh nhất quán (``<PERSON_1>``) và khôi phục được —
    đây là lựa chọn phù hợp khi gửi văn bản cho LLM.
    """
    return _default_engine().redact(text, operator=operator, **kwargs)


def entity_labels(default_only: bool = False) -> list[str]:
    """Danh sách nhãn thực thể. ``default_only`` chỉ lấy bộ che mặc định."""
    return [
        e["label"]
        for e in describe_entities()
        if not default_only or e["in_default_set"]
    ]
