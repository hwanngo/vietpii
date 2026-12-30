# Security policy

> Tiếng Việt ở dưới.

## Reporting a vulnerability

Please report privately through
[GitHub Security Advisories](https://github.com/hwanngo/vietpii/security/advisories/new).
Do not open a public issue for a vulnerability.

Expect a first reply within 7 days. If a fix is needed, we aim to publish it
together with an advisory crediting you, unless you prefer otherwise.

## What counts as a vulnerability here

This is a PII detection and redaction library, so the interesting class is
**data leaking through the redaction layer**:

- Input that makes `redact` return text still containing the PII it reported, or
  containing PII from a *different* document (state leaking between calls).
- A mapping file that reveals originals it should not, or a `hash` operator whose
  output lets the original be recovered without the key.
- Panics, out-of-bounds reads or memory unsafety reachable from untrusted input
  — above all through the C ABI (`vietpii-ffi`) or any binding built on it.
- Unbounded CPU or memory on a small input (algorithmic denial of service).
- Any network traffic from the core library. The core makes none.
- Any request from `vietpii-llm` to a public address, or to anything but loopback
  when the caller did not ask for a private network.

## What is NOT a vulnerability

**Missed PII is not a vulnerability — it is the known state of the tool.** Recall
is measurably below 1.0 and this is documented: see `docs/evaluation.md`. An
example the detector does not catch is a quality bug; please file it as a normal
issue, with the text that was missed (fabricated, never real personal data).

Likewise, this library is a technical tool and not a compliance control. Using it
does not by itself satisfy Law 91/2025/QH15 on personal data protection.

## Supported versions

Pre-1.0: only the latest released version gets fixes.

---

# Chính sách bảo mật

## Báo lỗi bảo mật

Báo riêng tư qua
[GitHub Security Advisories](https://github.com/hwanngo/vietpii/security/advisories/new).
Đừng mở issue công khai cho lỗi bảo mật.

Sẽ có phản hồi đầu trong vòng 7 ngày. Nếu cần vá, bản vá sẽ đi kèm một advisory
ghi công bạn, trừ khi bạn muốn khác.

## Thế nào là lỗi bảo mật ở đây

Đây là thư viện phát hiện và che PII, nên nhóm đáng quan tâm là **dữ liệu rò qua
tầng che**:

- Đầu vào khiến `redact` trả về văn bản vẫn còn PII mà nó đã báo, hoặc có PII của
  **tài liệu khác** (trạng thái rò giữa các lần gọi).
- Bảng ánh xạ để lộ bản gốc mà lẽ ra không, hoặc `hash` cho phép lần ngược về bản
  gốc khi không có khóa.
- Panic, đọc ngoài vùng, hay mất an toàn bộ nhớ chạm tới được từ đầu vào không
  tin cậy — nhất là qua C ABI (`vietpii-ffi`) và các binding dựng trên nó.
- Tốn CPU hoặc bộ nhớ không giới hạn với một đầu vào nhỏ.
- Bất kỳ lưu lượng mạng nào từ thư viện lõi. Lõi không gọi mạng.
- Bất kỳ request nào của `vietpii-llm` tới một địa chỉ công cộng, hoặc ra ngoài
  loopback khi người gọi không chọn mạng nội bộ.

## Thế nào là KHÔNG phải lỗi bảo mật

**Bỏ sót PII không phải lỗi bảo mật — đó là trạng thái đã biết của công cụ.**
Recall đo được là dưới 1,0 và điều này có trong tài liệu: xem
`docs/evaluation.md`. Một ca mà bộ nhận không bắt được là lỗi chất lượng; hãy mở
issue thường, kèm đoạn văn bản bị bỏ sót (**tự bịa**, tuyệt đối không dùng dữ
liệu cá nhân thật).

Tương tự, đây là công cụ kỹ thuật chứ không phải biện pháp tuân thủ. Dùng nó
không tự làm bạn tuân thủ Luật 91/2025/QH15.

## Phiên bản được hỗ trợ

Trước 1.0: chỉ bản phát hành mới nhất được vá.
