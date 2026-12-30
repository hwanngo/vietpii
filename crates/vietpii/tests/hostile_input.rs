//! Văn bản lạ không được làm engine sập hay treo.

use std::time::Instant;
use unicode_normalization::UnicodeNormalization;
use vietpii::{Engine, Operator};

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => (b as char).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

#[test]
fn percent_encoded_vietnamese_is_read_character_by_character() {
    let engine = Engine::builder()
        .decode_percent_encoding(true)
        .build()
        .unwrap();
    for text in [
        "nhà ở",
        "Nguyễn Văn An trú ở 12 Lê Lợi",
        "Trần Thị Ý, SĐT 0912345678",
        "Hồ sơ: Đặng Thị Ánh, ấp Ổ Ấp, xã Ía Ơ",
    ] {
        let text = encoded(text);
        for f in engine.analyze(&text) {
            assert_eq!(&text[f.start..f.end], f.text);
        }
    }
    let out = engine.redact(
        &encoded("Khách hàng Nguyễn Văn An đã đặt"),
        &Operator::default(),
    );
    assert_eq!(
        out.text,
        format!("{}<PERSON_1>{}", encoded("Khách hàng "), encoded(" đã đặt"))
    );
}

#[test]
fn an_invisible_character_after_the_plus_sign() {
    let engine = Engine::rules_only();
    for c in ['\u{2028}', '\u{2029}', '\u{200b}', '\u{feff}'] {
        let out = engine.redact(&format!("gọi +{c}84912345678 nhé"), &Operator::default());
        assert_eq!(out.text, "gọi <PHONE_1> nhé", "{c:?}");
    }
}

/// Gõ tách dấu: dấu thanh thuộc về tên, và hai người khác dấu là hai người.
#[test]
fn decomposed_text_keeps_its_marks_with_the_name() {
    let text: String = "Khách hàng: Nguyễn Văn Hà. Người bảo lãnh: Nguyễn Văn Hạ."
        .nfd()
        .collect();
    let out = Engine::rules_only().redact(&text, &Operator::default());
    let expected: String = "Khách hàng: <PERSON_1>. Người bảo lãnh: <PERSON_2>."
        .nfd()
        .collect();
    assert_eq!(out.text, expected);
    assert_eq!(out.restore(), text);
}

/// Dài gấp bốn thì chậm khoảng gấp bốn, không phải gấp mười sáu.
#[test]
fn a_repeated_word_on_one_line_takes_linear_time() {
    let engine = Engine::rules_only();
    let time = |unit: &str, bytes: usize| {
        let text = unit.repeat(bytes / unit.len());
        (0..3)
            .map(|_| {
                let from = Instant::now();
                std::hint::black_box(engine.analyze(&text));
                from.elapsed().as_secs_f64()
            })
            .fold(f64::MAX, f64::min)
    };
    let size = if cfg!(debug_assertions) {
        12_000
    } else {
        60_000
    };
    for unit in [
        "Hoa ",
        "Nguyễn Văn An ",
        "Chu Kim Lễ ",
        "\u{200b}",
        "Thôn ",
        "MST ",
        "Stt\t",
        "CCCD ",
        "Ông Nguyễn ",
        "P.",
        "Q.1 ",
        "Tp.",
        "Tổ 1 ",
        "0912 - 345 - 678, ",
    ] {
        let (short, long) = (time(unit, size), time(unit, 4 * size));
        assert!(
            long < 9.0 * short + 0.01,
            "{unit:?}: {short:.4} s rồi {long:.4} s"
        );
    }
}
