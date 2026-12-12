"""Use a locally hosted LLM as an extra PII source for Vietnamese text.

Dùng một LLM chạy trên máy bạn hoặc trong mạng nội bộ làm nguồn PII phụ trợ.

Gói này tách khỏi ``vietpii`` có chủ ý: nó đưa nguyên văn bản cần quét cho một
model, nên lựa chọn ấy phải nằm trong ``requirements.txt`` của bạn, nơi người
review code nhìn thấy, chứ không nấp sau một extra.

    from vietpii_llm import Engine, LocalModel

    engine = Engine(LocalModel.ollama("qwen2.5:7b"))
    for f in engine.analyze("Anh Nguyễn Văn An ở quận Bình Thạnh"):
        print(f.entity, f.text, f.recognizer)

Model chỉ **thêm** kết quả. Nó không xóa được thứ gì luật đã bắt được, nên một
model tệ làm kết quả nhiễu hơn chứ không làm mất những gì vốn tìm thấy.
"""

from ._vietpii_llm import Engine, Finding, LocalModel, Redaction, version

__all__ = ["Engine", "Finding", "LocalModel", "Redaction", "version"]
