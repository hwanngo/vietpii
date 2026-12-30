//! Python binding for `vietpii-llm`: a locally hosted LLM as an extra PII source.
//!
//! Binding Python cho `vietpii-llm`.
//!
//! # Vì sao đây là gói riêng, không phải `vietpii[llm]`
//!
//! Crate Rust `vietpii-llm` nằm tách khỏi `vietpii` để việc đưa văn bản cho một
//! model phải được viết ra trong `Cargo.toml` của người dùng, không lọt vào vì
//! mặc định. Bản dịch đúng của ma sát ấy sang Python là **một gói PyPI riêng**,
//! để lựa chọn ấy hiện ra trong `requirements.txt`, nơi người review nhìn thấy.
//! Một extra kiểu `vietpii[llm]` sẽ không làm được điều đó.
//!
//! # Vì sao nó mang `Engine` của riêng nó
//!
//! Hai extension PyO3 là hai module độc lập, không truyền được đối tượng Rust
//! cho nhau: `vietpii.Engine` giữ một `vietpii::Engine` mà module này không với
//! tới được. Nên gói này tự dựng engine của nó, thêm khoảng 1 MB vào wheel, đổi
//! lại `vietpii-py` không phải đổi một dòng nào và không có móc nào để lạm dụng.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
use std::time::Duration;
use vietpii::{Engine, Entity, Operator};
use vietpii_llm::{Api, LastError, LlmNer, PrivateHttp};

fn parse_entity(s: &str) -> PyResult<Entity> {
    s.parse::<Entity>()
        .map_err(|_| PyValueError::new_err(format!("unknown entity: {s}")))
}

/// Where the model is, and how to talk to it.
///
/// Chỗ model đang chạy. Mọi hàm dựng ở đây **chỉ chấp nhận loopback hoặc địa chỉ
/// mạng riêng** — lõi kiểm ở tầng địa chỉ IP, nên gói này không gửi được PII ra
/// Internet công cộng dù có muốn.
#[pyclass(name = "LocalModel", frozen)]
#[derive(Clone)]
struct PyLocalModel {
    host: String,
    port: u16,
    model: String,
    api: &'static str,
    token: Option<String>,
    private: bool,
    score: Option<f32>,
    max_tokens: Option<u32>,
    entities: Option<Vec<String>>,
    timeout_secs: Option<u64>,
}

impl PyLocalModel {
    fn base(host: &str, port: u16, model: &str, api: &'static str, private: bool) -> Self {
        Self {
            host: host.to_string(),
            port,
            model: model.to_string(),
            api,
            token: None,
            private,
            score: None,
            max_tokens: None,
            entities: None,
            timeout_secs: None,
        }
    }

    /// Kiểm địa chỉ mà không giữ lại gì. Dùng ở hàm dựng để lỗi nổ đúng chỗ.
    fn check_address(&self) -> PyResult<()> {
        let r = if self.private {
            PrivateHttp::private_network(&self.host, self.port)
        } else {
            PrivateHttp::loopback(&self.host, self.port)
        };
        r.map(|_| ())
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Dựng nguồn NER thật. Lỗi ở đây là lỗi của địa chỉ, không phải của mạng:
    /// không có gói nào được gửi cho tới khi engine chạy.
    fn build(&self) -> PyResult<LlmNer<PrivateHttp>> {
        let mut http = if self.private {
            PrivateHttp::private_network(&self.host, self.port)
        } else {
            PrivateHttp::loopback(&self.host, self.port)
        }
        .map_err(|e| PyValueError::new_err(e.to_string()))?;

        if let Some(t) = &self.token {
            http = http.with_bearer_token(t);
        }
        if let Some(s) = self.timeout_secs {
            http = http.with_timeout(Duration::from_secs(s));
        }

        let api = match self.api {
            "ollama" => Api::Ollama,
            "openai" => Api::OpenAi,
            "anthropic" => Api::Anthropic,
            other => return Err(PyValueError::new_err(format!("unknown api: {other}"))),
        };

        let mut ner = LlmNer::new(http, &self.model).with_api(api);
        if let Some(s) = self.score {
            ner = ner.with_score(s);
        }
        if let Some(n) = self.max_tokens {
            ner = ner.with_max_tokens(n);
        }
        if let Some(list) = &self.entities {
            let parsed: PyResult<Vec<Entity>> = list.iter().map(|s| parse_entity(s)).collect();
            ner = ner.with_entities(&parsed?);
        }
        Ok(ner)
    }
}

#[pymethods]
impl PyLocalModel {
    /// Ollama on this machine (127.0.0.1:11434).
    #[classmethod]
    fn ollama(_cls: &Bound<'_, PyType>, model: &str) -> Self {
        Self::base("127.0.0.1", 11434, model, "ollama", false)
    }

    /// llama.cpp on this machine (127.0.0.1:8080), OpenAI-compatible.
    #[classmethod]
    fn llama_cpp(_cls: &Bound<'_, PyType>, model: &str) -> Self {
        Self::base("127.0.0.1", 8080, model, "openai", false)
    }

    /// A model on this machine at an address you choose.
    #[classmethod]
    #[pyo3(signature = (host, port, model, api="ollama"))]
    fn loopback(
        _cls: &Bound<'_, PyType>,
        host: &str,
        port: u16,
        model: &str,
        api: &str,
    ) -> PyResult<Self> {
        let s = Self::base(host, port, model, static_api(api)?, false);
        s.check_address()?;
        Ok(s)
    }

    /// A model on your private network. Rejects any public address.
    #[classmethod]
    #[pyo3(signature = (host, port, model, api="openai", token=None))]
    fn private_network(
        _cls: &Bound<'_, PyType>,
        host: &str,
        port: u16,
        model: &str,
        api: &str,
        token: Option<String>,
    ) -> PyResult<Self> {
        let mut s = Self::base(host, port, model, static_api(api)?, true);
        s.token = token;
        s.check_address()?;
        Ok(s)
    }

    /// Điểm gán cho kết quả của model. Mặc định 0,55.
    fn with_score(&self, score: f32) -> Self {
        let mut s = self.clone();
        s.score = Some(score);
        s
    }

    /// Trần token cho một lần gọi. Mặc định 2048.
    fn with_max_tokens(&self, n: u32) -> Self {
        let mut s = self.clone();
        s.max_tokens = Some(n);
        s
    }

    /// Những thực thể hỏi model. Mặc định `["PERSON", "ADDRESS"]`.
    fn with_entities(&self, entities: Vec<String>) -> Self {
        let mut s = self.clone();
        s.entities = Some(entities);
        s
    }

    /// Hạn chờ cho một lần gọi, tính bằng giây.
    fn with_timeout(&self, seconds: u64) -> Self {
        let mut s = self.clone();
        s.timeout_secs = Some(seconds);
        s
    }

    fn __repr__(&self) -> String {
        format!(
            "LocalModel(host={:?}, port={}, model={:?}, api={:?})",
            self.host, self.port, self.model, self.api
        )
    }
}

fn static_api(s: &str) -> PyResult<&'static str> {
    match s {
        "ollama" => Ok("ollama"),
        "openai" => Ok("openai"),
        "anthropic" => Ok("anthropic"),
        other => Err(PyValueError::new_err(format!(
            "unknown api: {other}; expected ollama, openai or anthropic"
        ))),
    }
}

/// One detected entity.
#[pyclass(name = "Finding", frozen, get_all)]
#[derive(Clone)]
struct PyFinding {
    entity: String,
    start: usize,
    end: usize,
    char_start: usize,
    char_end: usize,
    score: f32,
    text: String,
    normalized: Option<String>,
    recognizer: String,
}

#[pymethods]
impl PyFinding {
    fn __repr__(&self) -> String {
        format!(
            "Finding(entity={:?}, text={:?}, score={:.2}, recognizer={:?})",
            self.entity, self.text, self.score, self.recognizer
        )
    }
}

fn to_finding(char_start: usize, f: &vietpii::Finding) -> PyFinding {
    PyFinding {
        entity: f.entity.label().to_string(),
        start: f.start,
        end: f.end,
        char_start,
        char_end: char_start + f.text.chars().count(),
        score: f.score,
        text: f.text.clone(),
        normalized: f.normalized.clone(),
        recognizer: f.recognizer.to_string(),
    }
}

/// Redacted text plus the mapping needed to restore it.
#[pyclass(name = "Redaction", frozen)]
struct PyRedaction {
    #[pyo3(get)]
    text: String,
    #[pyo3(get)]
    mapping: Vec<Py<PyDict>>,
    inner: vietpii::Redaction,
}

#[pymethods]
impl PyRedaction {
    fn __repr__(&self) -> String {
        format!(
            "Redaction(text={:?}, mapping={} entries)",
            self.text,
            self.mapping.len()
        )
    }

    /// Đưa giá trị thật trở lại trong chính văn bản đã che.
    fn restore(&self) -> String {
        self.inner.restore()
    }

    /// Đưa giá trị thật trở lại trong `text` — dùng cho câu trả lời của model.
    fn restore_in(&self, text: &str) -> String {
        self.inner.restore_in(text)
    }

    /// Mọi mục đều khôi phục được. Xem `restores_exactly`.
    fn is_fully_reversible(&self) -> bool {
        self.inner.is_fully_reversible()
    }

    /// Mỗi nhãn ứng với đúng một cách viết. Xem `restores_exactly`.
    fn is_byte_exact(&self) -> bool {
        self.inner.is_byte_exact()
    }

    /// Khôi phục có cho lại đúng nguyên bản hay không.
    ///
    /// Phép thử bạn thật sự cần: `is_fully_reversible` một mình có thể đúng mà
    /// khôi phục vẫn lệch (một giá trị viết hai cách, cùng một nhãn), còn `is_byte_exact` một
    /// mình có thể đúng một cách rỗng nghĩa (không mục nào khôi phục được).
    fn restores_exactly(&self) -> bool {
        self.inner.is_fully_reversible() && self.inner.is_byte_exact()
    }
}

/// A rules engine with a local LLM attached as an extra source.
///
/// Engine luật, cộng thêm một LLM làm nguồn phụ trợ. Model chỉ **thêm** kết
/// quả; nó không xóa được thứ gì luật đã bắt được.
#[pyclass(name = "Engine", frozen)]
struct PyEngine {
    inner: Engine,
    last_error: LastError,
}

#[pymethods]
impl PyEngine {
    #[new]
    #[pyo3(signature = (model, entities=None, threshold=None, allow_list=None))]
    fn new(
        model: PyRef<'_, PyLocalModel>,
        entities: Option<Vec<String>>,
        threshold: Option<f32>,
        allow_list: Option<Vec<String>>,
    ) -> PyResult<Self> {
        let ner = model.build()?;
        let last_error = ner.last_error();
        let mut b = Engine::builder().ner(ner);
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
        Ok(Self { inner, last_error })
    }

    /// Why the most recent model call failed, or `None` if it succeeded.
    ///
    /// Model hỏng thì `analyze` và `redact` vẫn trả kết quả của luật, nên đây là chỗ duy
    /// nhất thấy được điều đó.
    fn last_error(&self) -> Option<String> {
        self.last_error.get()
    }

    /// Những thực thể engine này đang bật.
    fn entities(&self) -> Vec<String> {
        self.inner
            .entities()
            .iter()
            .map(|e| e.label().to_string())
            .collect()
    }

    /// Phát hiện thực thể. Gọi model, nên có thể chậm và có thể lỗi mạng.
    fn analyze(&self, py: Python<'_>, text: &str) -> Vec<PyFinding> {
        let found = py.detach(|| self.inner.analyze(text));
        // Kết quả đã sắp theo vị trí: đếm tiếp từ kết quả trước, đừng đếm lại từ đầu.
        let (mut chars, mut counted) = (0, 0);
        found
            .iter()
            .map(|f| {
                chars += text[counted..f.start].chars().count();
                counted = f.start;
                to_finding(chars, f)
            })
            .collect()
    }

    /// Che PII. `operator` là một trong label, remove, mask, hash, pseudonymize.
    #[pyo3(signature = (text, operator="pseudonymize", key=None, keep_last=4, hash_len=8))]
    fn redact(
        &self,
        py: Python<'_>,
        text: &str,
        operator: &str,
        key: Option<Vec<u8>>,
        keep_last: usize,
        hash_len: usize,
    ) -> PyResult<PyRedaction> {
        if key.as_ref().is_some_and(Vec::is_empty) {
            return Err(PyValueError::new_err("the HMAC key must not be empty"));
        }
        let op = match operator {
            "label" => Operator::Label,
            "remove" => Operator::Remove,
            "mask" => Operator::Mask { keep_last, ch: '*' },
            "hash" => Operator::Hash {
                key: key.ok_or_else(|| PyValueError::new_err("operator 'hash' requires a key"))?,
                len: hash_len,
            },
            "pseudonymize" => Operator::Pseudonymize { key },
            other => {
                return Err(PyValueError::new_err(format!(
                    "unknown operator: {other}; expected one of label, remove, mask, hash, pseudonymize"
                )));
            }
        };
        let r = py.detach(|| self.inner.redact(text, &op));
        let mapping = r
            .mapping
            .iter()
            .map(|m| {
                let d = PyDict::new(py);
                d.set_item("placeholder", &m.placeholder)?;
                d.set_item("original", &m.original)?;
                d.set_item("entity", m.entity.label())?;
                d.set_item("start", m.start)?;
                d.set_item("end", m.end)?;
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
}

/// Phiên bản của lõi.
#[pyfunction]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[pymodule]
fn _vietpii_llm(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyLocalModel>()?;
    m.add_class::<PyFinding>()?;
    m.add_class::<PyRedaction>()?;
    m.add_class::<PyEngine>()?;
    m.add_function(wrap_pyfunction!(version, m)?)?;
    Ok(())
}
