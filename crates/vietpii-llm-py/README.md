<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii-llm (Python)

Use a locally hosted LLM as an extra PII source for Vietnamese text.

Dùng một LLM chạy trên máy bạn, hoặc trong mạng nội bộ, làm nguồn PII phụ trợ.

```bash
pip install vietpii-llm
```

```python
from vietpii_llm import Engine, LocalModel

engine = Engine(LocalModel.ollama("qwen2.5:7b"))

for f in engine.analyze("Tôi là Kso Hlum, ở buôn Đắk Tuar"):
    print(f.entity, f.text, f.recognizer)
# PERSON Kso Hlum llm
```

## Why this is a separate package

The Rust crate sits apart from `vietpii` so that handing your text to a model has
to be written down in your `Cargo.toml` — it cannot arrive as a default. A
`vietpii[llm]` extra would not carry that across; a separate package puts the
choice on its own line in `requirements.txt`, where a reviewer sees it.

Gói này cũng mang `Engine` của riêng nó, vì hai extension PyO3 là hai module độc
lập và không truyền được đối tượng Rust cho nhau. Giá phải trả là thêm khoảng
1 MB vào wheel; đổi lại `vietpii` không phải đổi một dòng nào.

## It cannot reach the public internet

Every constructor goes through a transport that resolves the host and **rejects
any address outside loopback or a private network**, at the IP level. If a name
resolves to both a private address and a public one, it is refused outright
rather than picking one — otherwise resolution order would decide where your data
goes.

```python
LocalModel.loopback("8.8.8.8", 443, "m")        # ValueError
LocalModel.private_network("8.8.8.8", 443, "m") # ValueError
```

Constructors: `LocalModel.ollama(model)`, `.llama_cpp(model)`,
`.loopback(host, port, model, api=...)` and
`.private_network(host, port, model, api=..., token=...)`, with `api` one of
`ollama`, `openai` or `anthropic`. Tuỳ chọn: `.with_score()`,
`.with_entities()`, `.with_max_tokens()`, `.with_timeout()`.

## The model can only add

A bad or hostile model makes results noisier; it cannot take away what the rules
already found. The core's threat model spells out what is and is not contained —
`crates/vietpii-llm/src/guard.rs` — and these are pinned as tests here:

| the model tries to | result |
|---|---|
| return a span that is not in the text | dropped; spans are anchored verbatim |
| label something as an entity you did not ask for | filtered out |
| suppress what the rules found | impossible; the engine only adds |

What is **not** contained: a prompt injection in the scanned text can make the
model report nothing. No guard here stops that. The damage is bounded
architecturally instead — the model is a supplementary source, so silencing it
returns you to rule-level results. Never make it your only source.

When the model cannot be reached or answers badly, you still get the rule-level
results and no exception. `engine.last_error()` returns the reason the most
recent call failed, or `None`.

## Redacting

`Engine.redact` mirrors the `vietpii` package, including the mapping and
`restore_in` for putting real values back into a model's answer.

Two reversibility flags, and neither means what it sounds like on its own:
`is_fully_reversible()` can be true while restore is not exact (one value written
two ways shares one label), and `is_byte_exact()` can be true vacuously (nothing was
restorable at all). Use `restores_exactly()`, which is the conjunction.

## Rules alone are already good

Rules-only reaches F1 0.956 for both `PERSON` and `ADDRESS` on the
hand-written set, against a design target of 0.80 — and it starts in 0.3 µs,
loads nothing, runs in WebAssembly and is reproducible. A model source gives up
that last property. Reach for it when you have spans the rules miss, such as
names outside the dictionary, not as a default.

## Licence

MIT OR Apache-2.0, matching the core.
