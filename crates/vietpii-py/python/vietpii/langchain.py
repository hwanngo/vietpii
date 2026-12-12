"""Che PII trước khi gửi prompt cho LLM, rồi khôi phục câu trả lời.

    from vietpii.langchain import Anonymizer

    anon = Anonymizer()
    safe = anon.anonymize("Anh Nguyễn Văn An, SĐT 0912345678, cần hỗ trợ")
    answer = llm.invoke(safe)            # LLM chỉ thấy <PERSON_1>, <PHONE_1>
    print(anon.deanonymize(answer))      # giá trị thật quay lại

Dùng được với LangChain qua ``RunnableLambda``::

    from langchain_core.runnables import RunnableLambda
    chain = RunnableLambda(anon.anonymize) | llm | RunnableLambda(anon.deanonymize)

Một bí danh ứng với một **giá trị**, không phải một cách viết: ``0912345678`` và
``+84 912 345 678`` dùng cùng ``<PHONE_1>``. Khi khôi phục, mọi chỗ nhận lại cách
viết gặp đầu tiên — đúng giá trị, có thể khác bản gốc từng byte.
"""

from __future__ import annotations

from . import Engine


class Anonymizer:
    """Giữ bảng bí danh qua nhiều lượt gọi, để cùng một người luôn cùng một nhãn.

    ``key`` (bytes) làm bí danh ổn định giữa các phiên: cùng giá trị, cùng khóa
    thì cùng nhãn, kể cả ở tiến trình khác.
    """

    def __init__(self, key: bytes | None = None, **engine_kwargs):
        self._engine = Engine(**engine_kwargs)
        self._key = key
        #: nhãn -> giá trị gốc, tích lũy qua các lần gọi ``anonymize``.
        self.mapping: dict[str, str] = {}

    def anonymize(self, text: str) -> str:
        """Thay PII bằng bí danh và ghi nhớ ánh xạ."""
        r = self._engine.redact(text, operator="pseudonymize", key=self._key)
        for m in r.mapping:
            # Lần đầu thấy nhãn nào thì giữ cách viết đó.
            self.mapping.setdefault(m["placeholder"], m["original"])
        return r.text

    def deanonymize(self, text: str) -> str:
        """Đưa giá trị gốc trở lại, dựa trên mọi lần ``anonymize`` trước đó."""
        out = text
        # Nhãn dài trước, để <PERSON_1> không ăn mất phần đầu của <PERSON_11>.
        for ph in sorted(self.mapping, key=len, reverse=True):
            out = out.replace(ph, self.mapping[ph])
        return out

    def reset(self) -> None:
        """Quên hết bí danh. Gọi khi chuyển sang một người dùng khác."""
        self.mapping.clear()

    def __repr__(self) -> str:
        return f"Anonymizer({len(self.mapping)} bí danh)"
