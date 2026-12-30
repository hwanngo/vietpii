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

import os
import re
import threading

from . import Engine

_LABEL = re.compile(r"<[A-Za-z0-9_]+>")


class Anonymizer:
    """Giữ bảng bí danh qua nhiều lượt gọi, để cùng một người luôn cùng một nhãn.

    ``key`` (bytes) làm bí danh ổn định giữa các phiên: cùng giá trị, cùng khóa
    thì cùng nhãn, kể cả ở tiến trình khác.
    """

    def __init__(self, key: bytes | None = None, **engine_kwargs):
        self._engine = Engine(**engine_kwargs)
        self._key = key
        # Không có khóa thì vẫn cần nhận ra cùng một giá trị ở các lượt sau: dùng một
        # khóa riêng của đối tượng này, rồi đổi mã băm thành số thứ tự.
        self._session = key if key is not None else os.urandom(32)
        self._numbered: dict[str, str] = {}
        self._count: dict[str, int] = {}
        # LangChain gọi song song (`batch`) trên cùng một đối tượng: hai luồng cùng cấp số
        # thì hai người chung một nhãn, và khôi phục trả nhầm người.
        self._lock = threading.Lock()
        #: nhãn -> giá trị gốc, tích lũy qua các lần gọi ``anonymize``.
        self.mapping: dict[str, str] = {}

    def anonymize(self, text: str) -> str:
        """Thay PII bằng bí danh và ghi nhớ ánh xạ."""
        r = self._engine.redact(text, operator="pseudonymize", key=self._session)
        raw = text.encode()
        taken = set(_LABEL.findall(text))
        out, done = [], 0
        with self._lock:
            for m in r.mapping:
                label = m["placeholder"]
                if self._key is None:
                    label = self._number(label, m["entity"], taken)
                # Lần đầu thấy nhãn nào thì giữ cách viết đó.
                self.mapping.setdefault(label, m["original"])
                out += [raw[done : m["start"]].decode(), label]
                done = m["end"]
        out.append(raw[done:].decode())
        return "".join(out)

    def _number(self, hashed: str, entity: str, taken: set[str]) -> str:
        while hashed not in self._numbered:
            self._count[entity] = self._count.get(entity, 0) + 1
            label = f"<{entity}_{self._count[entity]}>"
            if label not in taken:
                self._numbered[hashed] = label
        return self._numbered[hashed]

    def deanonymize(self, text) -> str:
        """Đưa giá trị gốc trở lại, dựa trên mọi lần ``anonymize`` trước đó.

        Nhận cả tin nhắn của model chat (đối tượng có ``.content`` là chuỗi).
        """
        if not isinstance(text, str):
            text = text.content
        return _LABEL.sub(lambda m: self.mapping.get(m[0], m[0]), text)

    def reset(self) -> None:
        """Quên hết bí danh. Gọi khi chuyển sang một người dùng khác."""
        with self._lock:
            self.mapping.clear()
            self._numbered.clear()
            self._count.clear()

    def __repr__(self) -> str:
        return f"Anonymizer({len(self.mapping)} bí danh)"
