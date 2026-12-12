"""Dùng vietpii làm recognizer cho Microsoft Presidio.

Cách dùng khuyến nghị::

    from presidio_analyzer.nlp_engine import NlpEngineProvider
    from vietpii.presidio import build_analyzer

    nlp = NlpEngineProvider(nlp_configuration={
        "nlp_engine_name": "spacy",
        "models": [{"lang_code": "vi", "model_name": "en_core_web_lg"}],
    }).create_engine()

    analyzer = build_analyzer(language="vi", nlp_engine=nlp)
    analyzer.analyze(text="SĐT 0912345678", language="vi")

``AnalyzerEngine()`` trần **không chạy được**: registry mặc định chỉ khai báo
``en``, nên ``analyze(..., language="vi")`` ném ``KeyError: 'vi'``. Muốn gắn
``VietPiiRecognizer`` vào một analyzer sẵn có thì analyzer ấy phải đã hỗ trợ
``vi``.

Ba điểm cần biết:

1. **Offset.** Presidio làm việc với ``str`` của Python nên offset phải tính theo
   ký tự. Recognizer này trả về ``char_start``/``char_end``; nếu dùng offset byte
   của lõi Rust thì span sẽ lệch trên mọi văn bản có dấu.
2. **Tên thực thể.** Nhãn của vietpii (``NATIONAL_ID``, ``PHONE``) không trùng tên
   Presidio (``PHONE_NUMBER``, ``CREDIT_CARD``...). :data:`ENTITY_MAP` đổi tên
   những cái tương đương; số còn lại giữ nguyên tên vietpii vì Presidio không có
   khái niệm tương ứng.
3. **Không cần mô hình NLP.** Ở chế độ chỉ-luật vietpii không dùng spaCy hay
   transformer nào. Nhưng ``AnalyzerEngine`` của Presidio vẫn tự dựng một
   NlpEngine cho ngôn ngữ của nó, nên việc cấu hình phần đó là chuyện của
   Presidio, không phải của vietpii.
"""

from __future__ import annotations

from typing import Iterable

from . import Engine, describe_entities

#: Nhãn vietpii -> tên thực thể Presidio, chỉ cho những cái thật sự tương đương.
ENTITY_MAP: dict[str, str] = {
    "PHONE": "PHONE_NUMBER",
    "EMAIL": "EMAIL_ADDRESS",
    "IP_ADDRESS": "IP_ADDRESS",
    "BANK_CARD": "CREDIT_CARD",
    "PERSON": "PERSON",
    "URL": "URL",
    "ADDRESS": "LOCATION",
}

#: Những nhãn chỉ có ở Việt Nam, giữ nguyên tên vietpii.
VN_ONLY: tuple[str, ...] = (
    "NATIONAL_ID",
    "PERSONAL_TAX_ID",
    "COMPANY_TAX_ID",
    "OLD_ID_CARD",
    "PASSPORT",
    "BANK_ACCOUNT",
    "LICENSE_PLATE",
)

_MISSING = (
    "cần presidio-analyzer để dùng vietpii.presidio: pip install 'vietpii[presidio]'"
)

try:
    from presidio_analyzer import EntityRecognizer, RecognizerResult

    _HAVE_PRESIDIO = True
except ImportError:  # pragma: no cover - phụ thuộc tùy chọn
    _HAVE_PRESIDIO = False


def presidio_name(vietpii_label: str) -> str:
    """Tên Presidio tương ứng với một nhãn vietpii."""
    return ENTITY_MAP.get(vietpii_label, vietpii_label)


def supported_entities(default_only: bool = True) -> list[str]:
    """Tên thực thể recognizer này báo ra, theo cách gọi của Presidio."""
    out: list[str] = []
    for e in describe_entities():
        if default_only and not e["in_default_set"]:
            continue
        name = presidio_name(e["label"])
        if name not in out:
            out.append(name)
    return out


if _HAVE_PRESIDIO:

    class VietPiiRecognizer(EntityRecognizer):  # type: ignore[misc]
        """Recognizer Presidio chạy trên lõi Rust của vietpii.

        Tham số giống :class:`vietpii.Engine`.
        """

        def __init__(
            self,
            entities: Iterable[str] | None = None,
            threshold: float | None = None,
            allow_list: Iterable[str] | None = None,
            supported_language: str = "vi",
        ):
            self._engine = Engine(
                entities=list(entities) if entities else None,
                threshold=threshold,
                allow_list=list(allow_list) if allow_list else None,
            )
            names: list[str] = []
            for label in self._engine.entities():
                name = presidio_name(label)
                if name not in names:
                    names.append(name)
            super().__init__(
                supported_entities=names,
                supported_language=supported_language,
                name="VietPiiRecognizer",
                version="0.1.0",
            )

        def load(self) -> None:
            """Không cần nạp gì: engine đã dựng xong trong ``__init__``."""

        def analyze(self, text, entities, nlp_artifacts=None):
            wanted = set(entities) if entities else None
            out = []
            for f in self._engine.analyze(text):
                name = presidio_name(f.entity)
                if wanted is not None and name not in wanted:
                    continue
                out.append(
                    RecognizerResult(
                        entity_type=name,
                        # Theo ký tự, không phải byte.
                        start=f.char_start,
                        end=f.char_end,
                        score=f.score,
                    )
                )
            return out

else:

    class VietPiiRecognizer:  # type: ignore[no-redef]
        """Bản giữ chỗ khi chưa cài Presidio."""

        def __init__(self, *args, **kwargs):
            raise ImportError(_MISSING)


def build_analyzer(language: str = "vi", nlp_engine=None, **kwargs):
    """``AnalyzerEngine`` chỉ chứa recognizer của vietpii.

    ``nlp_engine``: Presidio luôn cần một NlpEngine. vietpii không dùng nó, nhưng
    ``AnalyzerEngine`` vẫn gọi, nên hãy truyền engine bạn đã có. Để ``None`` thì
    Presidio tự dựng mặc định — việc này cần spaCy và một model cho ``language``.
    """
    if not _HAVE_PRESIDIO:  # pragma: no cover
        raise ImportError(_MISSING)
    from presidio_analyzer import AnalyzerEngine, RecognizerRegistry

    # RecognizerRegistry mặc định chỉ khai báo "en"; AnalyzerEngine từ chối nếu
    # ngôn ngữ của registry và của engine không khớp.
    registry = RecognizerRegistry(supported_languages=[language])
    registry.add_recognizer(VietPiiRecognizer(supported_language=language, **kwargs))
    return AnalyzerEngine(
        nlp_engine=nlp_engine,
        registry=registry,
        supported_languages=[language],
    )
