//! Binding WebAssembly cho [`vietpii`].
//!
//! Vì sao đáng có: ở chế độ chỉ-luật vietpii không cần mô hình nào, nên toàn bộ
//! việc phát hiện PII chạy được **ngay trong trình duyệt**. Văn bản của người
//! dùng không phải rời khỏi máy họ — đó là tính chất mà một API phía server
//! không thể có.
//!
//! ```js
//! import init, { Engine, analyze, redact } from "vietpii-wasm";
//! await init();
//!
//! analyze("SĐT 0912345678");
//! // [{ entity: "PHONE", start: 8, end: 18, charStart: 7, charEnd: 17, ... }]
//!
//! const engine = new Engine({ entities: ["PHONE", "EMAIL"], threshold: 0.5 });
//! engine.redact("liên hệ an@vd.vn", "label").text;  // "liên hệ <EMAIL>"
//! ```
//!
//! # Offset
//!
//! JavaScript đánh chỉ số chuỗi theo **đơn vị mã UTF-16**, Rust theo byte UTF-8.
//! Với tiếng Việt hai con số này luôn khác nhau. Mỗi kết quả vì vậy mang cả hai:
//! dùng `charStart`/`charEnd` cho `String.prototype.slice` của JS, còn
//! `start`/`end` chỉ đúng khi bạn làm việc trên `TextEncoder().encode(text)`.

use serde::Serialize;
use std::collections::HashMap;
use std::str::FromStr;
use vietpii::{Engine as Core, Entity, Finding, Mapping, Operator, Redaction};
use wasm_bindgen::prelude::*;

/// Một thực thể đã phát hiện, dạng object của JavaScript.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsFinding {
    entity: &'static str,
    /// Byte UTF-8.
    start: usize,
    /// Byte UTF-8.
    end: usize,
    /// Đơn vị mã UTF-16 — dùng cái này với `String.slice` của JS.
    char_start: usize,
    /// Đơn vị mã UTF-16.
    char_end: usize,
    score: f32,
    text: String,
    normalized: Option<String>,
    recognizer: &'static str,
    explanation: Vec<String>,
}

/// Một mục trong bảng ánh xạ khôi phục.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsMapping {
    placeholder: String,
    original: String,
    start: usize,
    end: usize,
    entity: &'static str,
    restorable: bool,
}

/// Kết quả che.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsRedaction {
    text: String,
    mapping: Vec<JsMapping>,
    fully_reversible: bool,
    byte_exact: bool,
}

/// Offset UTF-16 tương ứng với từng offset byte trong `bytes` (phải tăng dần).
///
/// Một lượt quét duy nhất; tính riêng từng kết quả sẽ là `O(n²)`.
fn to_utf16_offsets(text: &str, bytes: &[usize]) -> Vec<usize> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = text.char_indices();
    let mut next = iter.next();
    let mut units = 0usize;
    for &target in bytes {
        while let Some((b, c)) = next {
            if b >= target {
                break;
            }
            units += c.len_utf16();
            next = iter.next();
        }
        out.push(units);
    }
    out
}

fn convert(text: &str, findings: Vec<Finding>) -> Vec<JsFinding> {
    let mut positions = Vec::with_capacity(findings.len() * 2);
    for f in &findings {
        positions.push(f.start);
        positions.push(f.end);
    }
    let u16s = to_utf16_offsets(text, &positions);
    findings
        .into_iter()
        .enumerate()
        .map(|(i, f)| JsFinding {
            entity: f.entity.label(),
            start: f.start,
            end: f.end,
            char_start: u16s[i * 2],
            char_end: u16s[i * 2 + 1],
            score: f.score,
            text: f.text,
            normalized: f.normalized,
            recognizer: f.recognizer,
            explanation: f.explanation,
        })
        .collect()
}

fn to_js<T: Serialize>(v: &T) -> Result<JsValue, JsError> {
    serde_wasm_bindgen::to_value(v).map_err(|e| JsError::new(&e.to_string()))
}

/// Trả về `Err(thông điệp)` chứ không phải `JsError`: `JsError::new` chỉ gọi được
/// khi biên dịch cho wasm, nên phần logic này mới kiểm tra được bằng `cargo test`.
fn operator(name: &str, key: Option<String>, keep_last: f64) -> Result<Operator, String> {
    if key.as_deref() == Some("") {
        return Err("the HMAC key must not be empty".to_string());
    }
    // Nhận `f64` chứ không phải `usize`: wasm-bindgen lặng lẽ đổi -1 thành 4294967295, tức
    // "giữ lại tất cả". `contains` cũng loại NaN.
    if !(0.0..=f64::from(i32::MAX)).contains(&keep_last) {
        return Err(format!("keepLast is out of range: {keep_last}"));
    }
    let keep_last = keep_last as usize;
    Ok(match name {
        "label" => Operator::Label,
        "remove" => Operator::Remove,
        "mask" => Operator::Mask { keep_last, ch: '*' },
        "hash" => Operator::Hash {
            key: key
                .ok_or_else(|| "operator 'hash' requires a key".to_string())?
                .into_bytes(),
            len: 8,
        },
        "pseudonymize" => Operator::Pseudonymize {
            key: key.map(String::into_bytes),
        },
        other => {
            return Err(format!(
                "unknown operator: {other}; expected label, remove, mask, hash or pseudonymize"
            ));
        }
    })
}

/// Đặt hook in thông điệp panic ra console của trình duyệt.
///
/// Chạy tự động khi module được nạp. Không có nó, mọi panic chỉ hiện
/// `RuntimeError: unreachable` và không thể gỡ lỗi được.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// Tùy chọn khi dựng [`Engine`].
#[wasm_bindgen(typescript_custom_section)]
const TS_OPTIONS: &'static str = r#"
export interface EngineOptions {
  /** Chỉ bật những thực thể này. Bỏ trống = bộ mặc định. */
  entities?: string[];
  /** Ngưỡng điểm trong [0, 1]. */
  threshold?: number;
  /** Giá trị không bao giờ che (hotline, email hỗ trợ). */
  allowList?: string[];
}

export interface Finding {
  entity: string;
  /** Byte UTF-8. */
  start: number;
  /** Byte UTF-8. */
  end: number;
  /** Đơn vị mã UTF-16 — dùng với String.slice. */
  charStart: number;
  /** Đơn vị mã UTF-16. */
  charEnd: number;
  score: number;
  text: string;
  normalized?: string;
  recognizer: string;
  explanation: string[];
}

export interface Mapping {
  placeholder: string;
  original: string;
  /** Byte UTF-8, tính trên văn bản GỐC. */
  start: number;
  /** Byte UTF-8, tính trên văn bản GỐC. */
  end: number;
  entity: string;
  /** false thì `restore` bỏ qua dòng này. */
  restorable: boolean;
}

export interface Redaction {
  text: string;
  mapping: Mapping[];
  /** Mọi thực thể đều khôi phục được. */
  fullyReversible: boolean;
  /** Bí danh là song ánh, nên khôi phục ra đúng từng byte. */
  byteExact: boolean;
}

export interface EntityInfo {
  label: string;
  description: string;
  sensitivity: string;
  inDefaultSet: boolean;
}
"#;

/// Engine phát hiện PII.
#[wasm_bindgen]
pub struct Engine {
    inner: Core,
}

#[wasm_bindgen]
impl Engine {
    /// Dựng engine. `options` theo `EngineOptions`; `undefined` = mặc định.
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_optional_param_type = "EngineOptions")] options: Option<JsValue>,
    ) -> Result<Engine, JsError> {
        #[derive(serde::Deserialize, Default)]
        #[serde(rename_all = "camelCase", default)]
        struct Options {
            entities: Option<Vec<String>>,
            threshold: Option<f32>,
            allow_list: Option<Vec<String>>,
        }

        let opts: Options = match options {
            Some(v) if !v.is_undefined() && !v.is_null() => {
                // serde-wasm-bindgen chỉ hỏi những trường nó biết, nên `deny_unknown_fields`
                // không bắt được `allow_list` viết nhầm cho `allowList`.
                let given: HashMap<String, serde::de::IgnoredAny> =
                    serde_wasm_bindgen::from_value(v.clone())
                        .map_err(|e| JsError::new(&e.to_string()))?;
                if let Some(name) = given
                    .keys()
                    .find(|k| !["entities", "threshold", "allowList"].contains(&k.as_str()))
                {
                    return Err(JsError::new(&format!(
                        "unknown option: {name}; expected entities, threshold or allowList"
                    )));
                }
                serde_wasm_bindgen::from_value(v).map_err(|e| JsError::new(&e.to_string()))?
            }
            _ => Options::default(),
        };

        let mut b = Core::builder();
        if let Some(list) = opts.entities {
            let parsed: Result<Vec<Entity>, _> = list.iter().map(|s| Entity::from_str(s)).collect();
            b = b.entities(parsed.map_err(|e| JsError::new(&e.to_string()))?);
        }
        if let Some(t) = opts.threshold {
            b = b.threshold(t);
        }
        if let Some(a) = opts.allow_list {
            b = b.allow_list(a);
        }
        Ok(Engine {
            inner: b.build().map_err(|e| JsError::new(&e.to_string()))?,
        })
    }

    /// Những thực thể engine này đang bật.
    #[wasm_bindgen(getter)]
    pub fn entities(&self) -> Vec<String> {
        self.inner
            .entities()
            .iter()
            .map(|e| e.label().to_string())
            .collect()
    }

    /// Phát hiện thực thể.
    #[wasm_bindgen(unchecked_return_type = "Finding[]")]
    pub fn analyze(&self, text: &str) -> Result<JsValue, JsError> {
        to_js(&convert(text, self.inner.analyze(text)))
    }

    /// Che PII.
    #[wasm_bindgen(js_name = redact, unchecked_return_type = "Redaction")]
    pub fn redact(
        &self,
        text: &str,
        op: Option<String>,
        key: Option<String>,
        keep_last: Option<f64>,
    ) -> Result<JsValue, JsError> {
        let op = operator(
            op.as_deref().unwrap_or("pseudonymize"),
            key,
            keep_last.unwrap_or(4.0),
        )
        .map_err(|e| JsError::new(&e))?;
        let r = self.inner.redact(text, &op);
        to_js(&JsRedaction {
            fully_reversible: r.is_fully_reversible(),
            byte_exact: r.is_byte_exact(),
            text: r.text,
            mapping: r
                .mapping
                .into_iter()
                .map(|m| JsMapping {
                    placeholder: m.placeholder,
                    original: m.original,
                    start: m.start,
                    end: m.end,
                    entity: m.entity.label(),
                    restorable: m.restorable,
                })
                .collect(),
        })
    }
}

/// Phát hiện bằng engine mặc định, không cần dựng [`Engine`].
#[wasm_bindgen(unchecked_return_type = "Finding[]")]
pub fn analyze(text: &str) -> Result<JsValue, JsError> {
    to_js(&convert(text, Core::rules_only().analyze(text)))
}

/// Che bằng engine mặc định và bí danh nhất quán.
#[wasm_bindgen(unchecked_return_type = "Redaction")]
pub fn redact(text: &str, op: Option<String>) -> Result<JsValue, JsError> {
    Engine::new(None)?.redact(text, op, None, None)
}

/// Khôi phục văn bản từ bảng ánh xạ của một lần che trước.
///
/// Nhận `mapping` lấy từ `Redaction.mapping`, nên gọi được ở một lần tải trang
/// khác — chỉ cần giữ lại bảng ánh xạ.
#[wasm_bindgen]
pub fn restore(
    text: &str,
    #[wasm_bindgen(unchecked_param_type = "Mapping[]")] mapping: JsValue,
) -> Result<String, JsError> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct In {
        placeholder: String,
        original: String,
        #[serde(default)]
        restorable: bool,
    }
    let rows: Vec<In> =
        serde_wasm_bindgen::from_value(mapping).map_err(|e| JsError::new(&e.to_string()))?;
    // Dùng chính `restore_in` của lõi: nó đi một lượt, nên giá trị vừa trả vào không bị đọc
    // lại như một nhãn. Nó không nhìn tới loại và vị trí.
    let mapping = rows
        .into_iter()
        .map(|r| Mapping {
            placeholder: r.placeholder,
            entity: Entity::Person,
            original: r.original,
            start: 0,
            end: 0,
            restorable: r.restorable,
        })
        .collect();
    let text_only = Redaction {
        text: String::new(),
        mapping,
    };
    Ok(text_only.restore_in(text))
}

/// Mô tả mọi loại thực thể: nhãn, mô tả, mức nhạy cảm, có trong bộ mặc định.
#[wasm_bindgen(js_name = describeEntities, unchecked_return_type = "EntityInfo[]")]
pub fn describe_entities() -> Result<JsValue, JsError> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Row {
        label: &'static str,
        description: &'static str,
        sensitivity: &'static str,
        in_default_set: bool,
    }
    let rows: Vec<Row> = Entity::ALL
        .iter()
        .map(|e| Row {
            label: e.label(),
            description: e.description(),
            sensitivity: match e.sensitivity() {
                vietpii::Sensitivity::Sensitive => "sensitive",
                vietpii::Sensitivity::Basic => "basic",
                vietpii::Sensitivity::NotPersonal => "notPersonal",
            },
            in_default_set: e.in_default_set(),
        })
        .collect();
    to_js(&rows)
}

/// Phiên bản thư viện.
#[wasm_bindgen(js_name = version)]
pub fn version() -> String {
    vietpii::VERSION.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_match_javascript() {
        let text = "Anh Nguyễn gọi 0912345678";
        // JS: "Anh Nguyễn gọi 0912345678".indexOf("0912") === 15
        let at = text.find("0912").unwrap();
        let got = to_utf16_offsets(text, &[at, text.len()]);
        assert_eq!(got[0], 15);
        assert_eq!(got[1], text.chars().map(char::len_utf16).sum::<usize>());
    }

    #[test]
    fn emoji_counts_as_two_utf16_units() {
        let text = "🙂 0912345678";
        let at = text.find("0912").unwrap();
        // "🙂" là 1 ký tự, 4 byte, nhưng 2 đơn vị mã UTF-16; thêm dấu cách = 3.
        assert_eq!(to_utf16_offsets(text, &[at])[0], 3);
    }

    #[test]
    fn operator_names_are_validated() {
        assert!(operator("label", None, 4.0).is_ok());
        assert!(operator("hash", None, 4.0).is_err());
        assert!(operator("khong-co", None, 4.0).is_err());
    }

    #[test]
    fn an_empty_key_and_a_negative_tail_are_rejected() {
        assert!(operator("hash", Some(String::new()), 4.0).is_err());
        assert!(operator("pseudonymize", Some(String::new()), 4.0).is_err());
        for n in [-1.0, f64::NAN, f64::INFINITY, 4_294_967_295.0] {
            assert!(operator("mask", None, n).is_err(), "{n}");
        }
        assert!(operator("mask", None, 0.0).is_ok());
    }
}
