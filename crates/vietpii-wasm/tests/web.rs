//! Test chạy **trong** WebAssembly.
//!
//! ```text
//! wasm-pack test --node crates/vietpii-wasm
//! ```
//!
//! Những test này không trùng với test của lõi: chúng bắt loại lỗi chỉ xuất hiện
//! khi biên dịch sang wasm. Loại lỗi đó đã xảy ra thật — `SystemTime::now()`
//! panic trên `wasm32-unknown-unknown`, khiến mọi văn bản có dãy 12 chữ số làm
//! sập `analyze`, trong khi toàn bộ test native vẫn xanh. Một bộ test native,
//! dù đầy đủ đến đâu, cũng không thể thấy việc đó.

use vietpii_wasm::{Engine, analyze, describe_entities, redact, restore, version};
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;

/// Số kết quả trong một `JsValue` là mảng.
fn len_of(v: &JsValue) -> u32 {
    js_sys::Array::from(v).length()
}

fn field(v: &JsValue, key: &str) -> JsValue {
    js_sys::Reflect::get(v, &JsValue::from_str(key)).unwrap()
}

#[wasm_bindgen_test]
fn version_is_reported() {
    // Chỉ phần lõi mới phải là X.Y.Z. Đuôi prerelease (`-rc.1`) và build (`+abc`)
    // là hợp lệ theo SemVer, và bản `0.1.0-rc.1` đã làm đỏ chỗ này khi nó còn
    // đếm dấu chấm trên cả chuỗi.
    let v = version();
    let core = v.split(['-', '+']).next().unwrap_or("");
    assert_eq!(core.matches('.').count(), 2, "{v}");
    assert!(core.split('.').all(|p| p.parse::<u32>().is_ok()), "{v}");
}

#[wasm_bindgen_test]
fn describe_entities_lists_everything() {
    assert!(len_of(&describe_entities().unwrap()) >= 12);
}

#[wasm_bindgen_test]
fn a_bare_twelve_digit_number_does_not_panic() {
    // Chính xác là ca đã làm sập: `SystemTime::now()` trong đường kiểm tra số
    // định danh. Native thì chạy, wasm thì panic.
    assert_eq!(len_of(&analyze("001185123456").unwrap()), 1);
    assert_eq!(len_of(&analyze("883834167084").unwrap()), 0);
    assert_eq!(len_of(&analyze("MST cá nhân 001185123456").unwrap()), 1);
}

#[wasm_bindgen_test]
fn a_whole_document_runs() {
    let doc = "PHIẾU KHÁM BỆNH\n\
               Họ và tên: NGUYỄN THỊ BÍCH HỢP\n\
               Số CCCD: 001185123456\n\
               Địa chỉ: số 45 đường Giải Phóng, phường Phương Mai, quận Đống Đa, Hà Nội\n\
               Điện thoại: 0912 345 678\n\
               Số hồ sơ: BV2026/04512 — Chi phí: 2.450.000 đồng";
    assert!(len_of(&analyze(doc).unwrap()) >= 4);
}

#[wasm_bindgen_test]
fn every_entity_kind_runs_in_wasm() {
    // Mỗi recognizer có đường code riêng; đi hết một lượt để không recognizer
    // nào mang theo một lời gọi không dùng được trong wasm.
    for text in [
        "CCCD 001199012345",
        "MST cá nhân 001185123456",
        "MST 0101243150",
        "CMND 749058642",
        "hộ chiếu C1234567",
        "SĐT 0912345678",
        "an.nguyen@vd.vn",
        "https://vd.vn/a",
        "192.168.1.1",
        "thẻ 4111111111111111",
        "số tài khoản 19001234567",
        "biển số 30A-123.45",
        "Anh Nguyễn Văn An",
        "số 12 Lê Lợi, phường Bến Nghé, Quận 1",
    ] {
        let _ = analyze(text).unwrap();
    }
}

#[wasm_bindgen_test]
fn utf16_offsets_slice_correctly_in_js() {
    // Đây là lý do có charStart/charEnd: JS đánh chỉ số theo UTF-16.
    let text = "Kính gửi anh Nguyễn Văn An, số 0912345678";
    let found = analyze(text).unwrap();
    let arr = js_sys::Array::from(&found);
    assert!(arr.length() >= 2);
    let js_text = JsValue::from_str(text);
    for i in 0..arr.length() {
        let f = arr.get(i);
        let a = field(&f, "charStart").as_f64().unwrap() as u32;
        let b = field(&f, "charEnd").as_f64().unwrap() as u32;
        let expected = field(&f, "text").as_string().unwrap();
        // Cắt bằng chính String.prototype.slice của JS.
        let sliced = js_sys::JsString::from(js_text.clone())
            .slice(a, b)
            .as_string()
            .unwrap();
        assert_eq!(sliced, expected, "charStart/charEnd cắt sai");
    }
}

#[wasm_bindgen_test]
fn redact_and_restore_round_trip() {
    let text = "Anh Nguyễn Văn An gọi 0912345678";
    let r = redact(text, Some("pseudonymize".into())).unwrap();
    let redacted = field(&r, "text").as_string().unwrap();
    assert!(!redacted.contains("0912345678"), "{redacted}");
    assert!(field(&r, "byteExact").as_bool().unwrap());

    let back = restore(&redacted, field(&r, "mapping")).unwrap();
    assert_eq!(back, text);
}

#[wasm_bindgen_test]
fn restore_works_on_an_llm_answer() {
    let r = redact("Khách Trần Thị Mai, SĐT 0987654321", None).unwrap();
    let answer = "Đã gọi <PERSON_1> ở số <PHONE_1>.";
    let back = restore(answer, field(&r, "mapping")).unwrap();
    assert!(back.contains("Trần Thị Mai"), "{back}");
    assert!(back.contains("0987654321"), "{back}");
}

#[wasm_bindgen_test]
fn engine_options_are_honoured() {
    let opts = js_sys::Object::new();
    let arr = js_sys::Array::new();
    arr.push(&JsValue::from_str("PHONE"));
    js_sys::Reflect::set(&opts, &"entities".into(), &arr).unwrap();
    js_sys::Reflect::set(&opts, &"threshold".into(), &JsValue::from_f64(0.5)).unwrap();

    let engine = Engine::new(Some(opts.into())).unwrap();
    assert_eq!(engine.entities(), vec!["PHONE".to_string()]);
    let found = engine.analyze("Anh An, SĐT 0912345678, an@vd.vn").unwrap();
    assert_eq!(len_of(&found), 1);
}

#[wasm_bindgen_test]
fn unknown_entity_is_an_error_not_a_panic() {
    let opts = js_sys::Object::new();
    let arr = js_sys::Array::new();
    arr.push(&JsValue::from_str("KHONG_CO"));
    js_sys::Reflect::set(&opts, &"entities".into(), &arr).unwrap();
    assert!(Engine::new(Some(opts.into())).is_err());
}

#[wasm_bindgen_test]
fn a_misspelt_option_is_an_error() {
    let opts = js_sys::Object::new();
    js_sys::Reflect::set(&opts, &"allow_list".into(), &js_sys::Array::new()).unwrap();
    assert!(Engine::new(Some(opts.into())).is_err());
    assert!(Engine::new(Some(js_sys::Object::new().into())).is_ok());
}

#[wasm_bindgen_test]
fn a_negative_tail_is_an_error() {
    let engine = Engine::new(None).unwrap();
    let mask = |n| engine.redact("SĐT 0912345678", Some("mask".into()), None, Some(n));
    assert!(mask(-1.0).is_err());
    assert!(mask(2.0).is_ok());
}

#[wasm_bindgen_test]
fn a_restored_value_is_not_read_as_a_label() {
    let row = |placeholder: &str, original: &str| {
        let o = js_sys::Object::new();
        js_sys::Reflect::set(&o, &"placeholder".into(), &placeholder.into()).unwrap();
        js_sys::Reflect::set(&o, &"original".into(), &original.into()).unwrap();
        js_sys::Reflect::set(&o, &"restorable".into(), &JsValue::TRUE).unwrap();
        o
    };
    let mapping = js_sys::Array::of2(&row("<PERSON_1>", "x <PHONE_1>"), &row("<PHONE_1>", "09"));
    let back = restore("<PERSON_1> <PHONE_1>", mapping.into()).unwrap();
    assert_eq!(back, "x <PHONE_1> 09");
}

#[wasm_bindgen_test]
fn unknown_operator_is_an_error_not_a_panic() {
    assert!(redact("x", Some("khong-co".into())).is_err());
}

#[wasm_bindgen_test]
fn odd_inputs_do_not_panic() {
    for text in ["", " ", "\n\n", "🙂🙂", "0", "+84", "...", "\u{0301}"] {
        let _ = analyze(text).unwrap();
        let _ = redact(text, None).unwrap();
    }
}
