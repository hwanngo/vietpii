//! Giải mã percent-encoding: tùy chọn, mặc định TẮT.

use vietpii::{Engine, Operator, entity::Entity};

fn names(e: &Engine, text: &str) -> Vec<String> {
    e.analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| f.text)
        .collect()
}

#[test]
fn off_by_default() {
    let got = names(&Engine::rules_only(), "Tran%20Thi%20Mai%20Khuyen");
    assert!(got.is_empty(), "mặc định phải không giải mã: {got:?}");
}

#[test]
fn ascii_escapes_are_decoded_when_asked() {
    let e = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine dựng được");
    let got = names(&e, "Tran%20Thi%20Mai%20Khuyen");
    assert_eq!(got.len(), 1, "{got:?}");
    // Span phải trỏ vào văn bản GỐC, tức dạng còn mã hóa, để che đúng byte.
    assert!(
        got[0].contains("%20"),
        "span phải là nguyên văn gốc: {got:?}"
    );
}

#[test]
fn multibyte_escapes_are_decoded_too() {
    // "Trần Thị Mai" mã hóa UTF-8 -> percent.
    let e = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine dựng được");
    let got = names(&e, "Tr%E1%BA%A7n%20Th%E1%BB%8B%20Mai");
    assert_eq!(got.len(), 1, "{got:?}");
}

#[test]
fn redaction_replaces_the_encoded_bytes() {
    let e = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine dựng được");
    let out = e.redact("Ten: Tran%20Thi%20Mai%20Khuyen roi", &Operator::default());
    assert!(!out.text.contains("Tran%20Thi"), "{:?}", out.text);
    assert!(out.text.starts_with("Ten: "), "{:?}", out.text);
    assert!(out.text.ends_with(" roi"), "{:?}", out.text);
}

#[test]
fn a_percent_sign_in_ordinary_text_is_left_alone() {
    let e = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .expect("engine dựng được");
    // Không phải escape hợp lệ (thiếu chữ số hex) -> giữ nguyên.
    assert!(names(&e, "Giảm giá 20% cho đơn trên 500k").is_empty());
    assert_eq!(
        e.redact("Lãi 5%/năm, giảm 20%", &Operator::default()).text,
        "Lãi 5%/năm, giảm 20%"
    );
}
