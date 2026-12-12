//! Python binding cho [`vietpii`], qua PyO3.
//!
//! Lớp Python nằm ở `python/vietpii/`; module này chỉ phơi phần lõi Rust ra dưới
//! tên `vietpii._vietpii`.
//!
//! Thiết kế: GIL được **nhả ra** trong lúc phân tích (`allow_threads`), nên một
//! tiến trình Python nhiều luồng vẫn dùng được nhiều nhân. Đây là lý do chính
//! khiến binding này nhanh hơn một recognizer viết bằng Python thuần.

use pyo3::exceptions::{PyIOError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use std::str::FromStr;
use vietpii::{Engine, Entity, Finding, Operator};

/// Một thực thể đã phát hiện.
#[pyclass(name = "Finding", frozen, get_all)]
#[derive(Clone)]
struct PyFinding {
    /// Nhãn loại thực thể, ví dụ `"PHONE"`.
    entity: String,
    /// Byte bắt đầu trong văn bản gốc (UTF-8).
    start: usize,
    /// Byte kết thúc (exclusive), tính theo byte.
    end: usize,
    /// Ký tự bắt đầu — dùng cái này để cắt `str` của Python.
    char_start: usize,
    /// Ký tự kết thúc (exclusive).
    char_end: usize,
    /// Điểm tin cậy trong `[0, 1]`.
    score: f32,
    /// Nguyên văn đoạn đã khớp.
    text: String,
    /// Dạng chuẩn hóa, nếu có (`+84912345678` cho số điện thoại).
    normalized: Option<String>,
    /// Tên bộ nhận diện đã sinh ra kết quả này.
    recognizer: String,
    /// Các lý do cộng/trừ điểm, để kiểm tra lại bằng mắt.
    explanation: Vec<String>,
}

impl PyFinding {
    fn build(f: Finding, char_start: usize, char_end: usize) -> Self {
        Self {
            entity: f.entity.label().to_string(),
            start: f.start,
            end: f.end,
            char_start,
            char_end,
            score: f.score,
            text: f.text,
            normalized: f.normalized,
            recognizer: f.recognizer.to_string(),
            explanation: f.explanation,
        }
    }
}

/// Offset ký tự tương ứng với từng offset byte trong `bytes` (phải tăng dần).
///
/// Một lượt quét duy nhất. Tính riêng cho từng kết quả bằng
/// `text[..start].chars().count()` sẽ là `O(n²)` trên văn bản dài.
fn to_char_offsets(text: &str, bytes: &[usize]) -> Vec<usize> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = text.char_indices();
    let mut next = iter.next();
    let mut n_chars = 0usize;
    for &target in bytes {
        while let Some((b, _)) = next {
            if b >= target {
                break;
            }
            n_chars += 1;
            next = iter.next();
        }
        out.push(n_chars);
    }
    out
}

/// Gắn offset ký tự cho một danh sách kết quả đã sắp theo `start`.
///
/// Python đánh chỉ số `str` theo ký tự, Rust theo byte. Với tiếng Việt hai con
/// số này luôn khác nhau, nên binding phải trả về cả hai — nếu không người dùng
/// cắt `text[f.start:f.end]` sẽ ra đoạn lệch.
fn findings_with_chars(text: &str, findings: Vec<Finding>) -> Vec<PyFinding> {
    let mut positions = Vec::with_capacity(findings.len() * 2);
    for f in &findings {
        positions.push(f.start);
        positions.push(f.end);
    }
    let chars = to_char_offsets(text, &positions);
    findings
        .into_iter()
        .enumerate()
        .map(|(i, f)| PyFinding::build(f, chars[i * 2], chars[i * 2 + 1]))
        .collect()
}

#[pymethods]
impl PyFinding {
    fn __repr__(&self) -> String {
        format!(
            "Finding(entity={:?}, start={}, end={}, score={:.2}, text={:?})",
            self.entity, self.start, self.end, self.score, self.text
        )
    }

    /// `(start, end)` theo **byte** — để cắt `text.encode()[start:end]`.
    fn span(&self) -> (usize, usize) {
        (self.start, self.end)
    }

    /// `(char_start, char_end)` — để cắt `text[a:b]` như bình thường trong Python.
    fn char_span(&self) -> (usize, usize) {
        (self.char_start, self.char_end)
    }
}

/// Kết quả che, kèm bảng ánh xạ để khôi phục.
#[pyclass(name = "Redaction", frozen)]
struct PyRedaction {
    /// Văn bản đã che.
    #[pyo3(get)]
    text: String,
    /// Danh sách `{placeholder, original, start, end, entity, restorable}`.
    #[pyo3(get)]
    mapping: Vec<Py<PyDict>>,
    inner: vietpii::Redaction,
}

#[pymethods]
impl PyRedaction {
    fn __repr__(&self) -> String {
        format!(
            "Redaction(text={:?}, mapping={} mục)",
            self.text,
            self.mapping.len()
        )
    }

    /// Khôi phục văn bản đã che về giá trị gốc.
    fn restore(&self) -> String {
        self.inner.restore()
    }

    /// Khôi phục giá trị gốc trong một văn bản khác — ví dụ câu trả lời của LLM.
    fn restore_in(&self, text: &str) -> String {
        self.inner.restore_in(text)
    }

    /// Mọi giá trị đều khôi phục được.
    fn is_fully_reversible(&self) -> bool {
        self.inner.is_fully_reversible()
    }

    /// Khôi phục sẽ ra đúng văn bản gốc từng byte.
    fn is_byte_exact(&self) -> bool {
        self.inner.is_byte_exact()
    }
}

fn parse_entity(s: &str) -> PyResult<Entity> {
    Entity::from_str(s).map_err(|e| PyValueError::new_err(e.to_string()))
}

fn build_operator(
    name: &str,
    key: Option<&[u8]>,
    keep_last: usize,
    hash_len: usize,
) -> PyResult<Operator> {
    Ok(match name {
        "label" => Operator::Label,
        "remove" => Operator::Remove,
        "mask" => Operator::Mask { keep_last, ch: '*' },
        "hash" => Operator::Hash {
            key: key
                .ok_or_else(|| PyValueError::new_err("operator 'hash' cần tham số key"))?
                .to_vec(),
            len: hash_len,
        },
        "pseudonymize" => Operator::Pseudonymize {
            key: key.map(<[u8]>::to_vec),
        },
        other => {
            return Err(PyValueError::new_err(format!(
                "operator không hợp lệ: {other:?}; chọn một trong \
                 label, remove, mask, hash, pseudonymize"
            )));
        }
    })
}

/// Engine phát hiện PII.
///
/// ```python
/// from vietpii import Engine
/// engine = Engine()
/// engine.analyze("SĐT 0912345678")
/// engine.redact("SĐT 0912345678")
/// ```
#[pyclass(name = "Engine", frozen)]
struct PyEngine {
    inner: Engine,
}

#[pymethods]
impl PyEngine {
    /// Dựng engine.
    ///
    /// `entities`: danh sách nhãn cần bật; `None` nghĩa là bộ mặc định.
    /// `threshold`: ngưỡng điểm trong `[0, 1]`.
    /// `allow_list`: những giá trị không bao giờ che (hotline, email hỗ trợ).
    #[new]
    #[pyo3(signature = (entities=None, threshold=None, allow_list=None))]
    fn new(
        entities: Option<Vec<String>>,
        threshold: Option<f32>,
        allow_list: Option<Vec<String>>,
    ) -> PyResult<Self> {
        let mut b = Engine::builder();
        if let Some(list) = entities {
            let parsed: PyResult<Vec<Entity>> = list.iter().map(|s| parse_entity(s)).collect();
            b = b.entities(parsed?);
        }
        if let Some(t) = threshold {
            b = b.threshold(t);
        }
        if let Some(a) = allow_list {
            b = b.allow_list(a);
        }
        let inner = b
            .build()
            .map_err(|e| PyValueError::new_err(e.to_string()))?;
        Ok(Self { inner })
    }

    /// Những thực thể engine này đang bật.
    fn entities(&self) -> Vec<String> {
        self.inner
            .entities()
            .iter()
            .map(|e| e.label().to_string())
            .collect()
    }

    /// Phát hiện thực thể. Offset tính theo **byte UTF-8**, không phải ký tự.
    fn analyze(&self, py: Python<'_>, text: &str) -> Vec<PyFinding> {
        // Nhả GIL: phần nặng là Rust thuần, không chạm vào đối tượng Python.
        py.detach(|| findings_with_chars(text, self.inner.analyze(text)))
    }

    /// Phát hiện trên nhiều văn bản, chạy song song bằng rayon.
    fn analyze_batch(&self, py: Python<'_>, texts: Vec<String>) -> Vec<Vec<PyFinding>> {
        py.detach(|| {
            let refs: Vec<&str> = texts.iter().map(String::as_str).collect();
            self.inner
                .analyze_batch(&refs)
                .into_iter()
                .zip(&refs)
                .map(|(v, t)| findings_with_chars(t, v))
                .collect()
        })
    }

    /// Che PII.
    ///
    /// `operator`: `label`, `remove`, `mask`, `hash` hoặc `pseudonymize`.
    #[pyo3(signature = (text, operator="pseudonymize", key=None, keep_last=4, hash_len=8))]
    fn redact(
        &self,
        py: Python<'_>,
        text: &str,
        operator: &str,
        key: Option<&[u8]>,
        keep_last: usize,
        hash_len: usize,
    ) -> PyResult<PyRedaction> {
        let op = build_operator(operator, key, keep_last, hash_len)?;
        let r = py.detach(|| self.inner.redact(text, &op));
        let mapping = r
            .mapping
            .iter()
            .map(|m| -> PyResult<Py<PyDict>> {
                let d = PyDict::new(py);
                d.set_item("placeholder", &m.placeholder)?;
                d.set_item("original", &m.original)?;
                d.set_item("start", m.start)?;
                d.set_item("end", m.end)?;
                d.set_item("entity", m.entity.label())?;
                d.set_item("restorable", m.restorable)?;
                Ok(d.unbind())
            })
            .collect::<PyResult<Vec<_>>>()?;
        Ok(PyRedaction {
            text: r.text.clone(),
            mapping,
            inner: r,
        })
    }

    fn __repr__(&self) -> String {
        format!(
            "Engine(entities={}, ner={})",
            self.inner.entities().len(),
            self.inner.has_ner()
        )
    }
}

/// Mô tả một loại thực thể.
#[pyfunction]
fn describe_entities(py: Python<'_>) -> PyResult<Py<PyList>> {
    let list = PyList::empty(py);
    for e in Entity::ALL {
        let d = PyDict::new(py);
        d.set_item("label", e.label())?;
        d.set_item("description", e.description())?;
        d.set_item(
            "sensitivity",
            match e.sensitivity() {
                vietpii::Sensitivity::Sensitive => "sensitive",
                vietpii::Sensitivity::Basic => "basic",
                vietpii::Sensitivity::NotPersonal => "not_personal",
            },
        )?;
        d.set_item("in_default_set", e.in_default_set())?;
        list.append(d)?;
    }
    Ok(list.unbind())
}

/// Phát hiện nhanh bằng engine mặc định, không cần dựng `Engine`.
#[pyfunction]
fn analyze(py: Python<'_>, text: &str) -> Vec<PyFinding> {
    py.detach(|| findings_with_chars(text, Engine::rules_only().analyze(text)))
}

/// Đọc file JSONL và che một trường, ghi ra file khác.
///
/// Có mặt ở đây vì vòng lặp nằm hẳn trong Rust: một file log vài trăm nghìn dòng
/// xử lý ở Python sẽ mất phần lớn thời gian cho việc qua lại biên ngôn ngữ.
#[pyfunction]
#[pyo3(signature = (src, dst, field="text", operator="pseudonymize"))]
fn redact_jsonl(
    py: Python<'_>,
    src: &str,
    dst: &str,
    field: &str,
    operator: &str,
) -> PyResult<usize> {
    let op = build_operator(operator, None, 4, 8)?;
    py.detach(|| {
        let engine = Engine::rules_only();
        let input = std::fs::read_to_string(src).map_err(|e| PyIOError::new_err(e.to_string()))?;
        let mut out = String::with_capacity(input.len());
        let mut n = 0usize;
        for line in input.lines() {
            if line.trim().is_empty() {
                continue;
            }
            // Giữ nguyên dòng không phân tích được thay vì làm hỏng cả file.
            match json_str_field(line, field) {
                Some((a, b)) => {
                    let raw = &line[a..b];
                    let decoded = unescape(raw);
                    let r = engine.redact(&decoded, &op);
                    out.push_str(&line[..a]);
                    out.push_str(&escape(&r.text));
                    out.push_str(&line[b..]);
                    n += 1;
                }
                None => out.push_str(line),
            }
            out.push('\n');
        }
        std::fs::write(dst, out).map_err(|e| PyIOError::new_err(e.to_string()))?;
        Ok(n)
    })
}

/// Tìm `"field":"..."` và trả về khoảng byte của phần giá trị, chưa giải mã.
fn json_str_field(line: &str, field: &str) -> Option<(usize, usize)> {
    let needle = format!("\"{field}\"");
    let mut at = line.find(&needle)? + needle.len();
    let b = line.as_bytes();
    while at < b.len() && (b[at] as char).is_whitespace() {
        at += 1;
    }
    if at >= b.len() || b[at] != b':' {
        return None;
    }
    at += 1;
    while at < b.len() && (b[at] as char).is_whitespace() {
        at += 1;
    }
    if at >= b.len() || b[at] != b'"' {
        return None;
    }
    let start = at + 1;
    let mut i = start;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'"' => return Some((start, i)),
            _ => i += 1,
        }
    }
    None
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('u') => {
                let hex: String = it.by_ref().take(4).collect();
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(c) => out.push(c),
                    None => out.push('\u{fffd}'),
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[pymodule]
fn _vietpii(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", vietpii::VERSION)?;
    m.add("DEFAULT_THRESHOLD", vietpii::DEFAULT_THRESHOLD)?;
    m.add_class::<PyEngine>()?;
    m.add_class::<PyFinding>()?;
    m.add_class::<PyRedaction>()?;
    m.add_function(wrap_pyfunction!(analyze, m)?)?;
    m.add_function(wrap_pyfunction!(describe_entities, m)?)?;
    m.add_function(wrap_pyfunction!(redact_jsonl, m)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn char_offsets_track_multibyte_text() {
        let text = "Anh Nguyễn gọi 0912345678";
        let bytes = [
            0usize,
            text.find("Nguyễn").unwrap(),
            text.find("0912").unwrap(),
            text.len(),
        ];
        let chars = to_char_offsets(text, &bytes);
        assert_eq!(chars[0], 0);
        assert_eq!(chars[1], 4, "Nguyễn bắt đầu ở ký tự thứ 4");
        assert_eq!(text.chars().nth(chars[1]), Some('N'));
        assert_eq!(chars[3], text.chars().count());
        // Cắt theo offset ký tự phải ra đúng đoạn.
        let c: Vec<char> = text.chars().collect();
        let s: String = c[chars[2]..chars[3]].iter().collect();
        assert_eq!(s, "0912345678");
    }

    #[test]
    fn json_field_is_located_and_round_trips() {
        let line = r#"{"id":1,"text":"SĐT 0912345678","ok":true}"#;
        let (a, b) = json_str_field(line, "text").unwrap();
        assert_eq!(&line[a..b], "SĐT 0912345678");
        assert_eq!(unescape(&escape("a\"b\\c\nd")), "a\"b\\c\nd");
    }

    #[test]
    fn escaped_quote_inside_value_does_not_end_it() {
        let line = r#"{"text":"anh \"An\" goi 0912345678","x":2}"#;
        let (a, b) = json_str_field(line, "text").unwrap();
        assert_eq!(unescape(&line[a..b]), r#"anh "An" goi 0912345678"#);
    }

    #[test]
    fn missing_field_is_reported() {
        assert!(json_str_field(r#"{"a":1}"#, "text").is_none());
        assert!(json_str_field(r#"{"text":5}"#, "text").is_none());
    }

    #[test]
    fn operator_names_are_validated() {
        assert!(build_operator("label", None, 4, 8).is_ok());
        assert!(
            build_operator("hash", None, 4, 8).is_err(),
            "hash phải cần key"
        );
        assert!(build_operator("hash", Some(b"k"), 4, 8).is_ok());
        assert!(build_operator("khong-co", None, 4, 8).is_err());
    }
}
