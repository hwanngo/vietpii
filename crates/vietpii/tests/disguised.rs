//! Giá trị mang ký tự ẩn, chữ số fullwidth, chữ `O` thay số `0`, và vài nhãn viết tắt.
//! Mọi giá trị đều bịa.

use vietpii::{Engine, Entity, Operator};

fn found(entity: Entity, text: &str) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| {
            assert_eq!(
                f.text,
                text[f.start..f.end],
                "span phải trỏ vào văn bản gốc"
            );
            f.text
        })
        .collect()
}

#[test]
fn hidden_characters_do_not_hide_a_value() {
    for (entity, label, value) in [
        (Entity::Passport, "Hộ chiếu", "C12\u{200b}34567"),
        (Entity::HealthInsurance, "BHYT", "DN4\u{200b}790123456789"),
        (Entity::DateOfBirth, "Ngày sinh", "15/\u{200b}03/1985"),
        (Entity::LicensePlate, "Biển số", "51H\u{200b}-123.45"),
        (Entity::Email, "Email", "mai\u{00ad}.khuyen@example.com"),
        (Entity::IpAddress, "IP", "203\u{200b}.113.131.10"),
    ] {
        assert_eq!(found(entity, &format!("{label}: {value} nhé")), [value]);
    }
}

#[test]
fn fullwidth_values_are_read() {
    for (entity, label, value) in [
        (Entity::NationalId, "CCCD", "０７９０８５１２３４５６"),
        (Entity::Phone, "SĐT", "０９１２３４５６７８"),
        (Entity::BankCard, "Thẻ", "４１１１１１１１１１１１１１１１"),
        (Entity::DateOfBirth, "Ngày sinh", "１５/０３/１９８５"),
        (Entity::Email, "Email", "mai.khuyen＠example.com"),
    ] {
        assert_eq!(found(entity, &format!("{label}: {value} nhé")), [value]);
    }
}

#[test]
fn the_letter_o_typed_for_zero_is_read_as_zero() {
    assert_eq!(
        found(Entity::NationalId, "CCCD: O79085123456"),
        ["O79085123456"]
    );
    assert_eq!(
        found(Entity::Phone, "sđt o912 345 678 nhé"),
        ["o912 345 678"]
    );
    for text in ["mã O12345678", "PO2024123456", "đơn SO-912345678"] {
        assert!(found(Entity::Phone, text).is_empty(), "{text}");
        assert!(found(Entity::NationalId, text).is_empty(), "{text}");
    }
}

/// Phần không phải PII phải còn nguyên từng byte, kể cả ký tự ẩn.
#[test]
fn redaction_leaves_everything_else_untouched() {
    let text = "\u{feff}Ｇọi\u{200b} cho ０９１２３４５６７８\u{200b}, “nhé”";
    let out = Engine::default().redact(
        text,
        &Operator::Mask {
            ch: '*',
            keep_last: 0,
        },
    );
    assert!(
        out.text.starts_with("\u{feff}Ｇọi\u{200b} cho "),
        "{:?}",
        out.text
    );
    assert!(out.text.ends_with("\u{200b}, “nhé”"), "{:?}", out.text);
}

#[test]
fn abbreviated_and_programmatic_labels() {
    for (entity, text, value) in [
        (
            Entity::PersonalTaxId,
            "mst_ca_nhan: 8123456789",
            "8123456789",
        ),
        (
            Entity::PersonalTaxId,
            r#"{"mstCaNhan":"8123456789"}"#,
            "8123456789",
        ),
        (Entity::PersonalTaxId, "MSTCN: 8123456789", "8123456789"),
        (Entity::SocialInsurance, "maBHXH: 7912345678", "7912345678"),
        (Entity::Passport, "HC: C1234567", "C1234567"),
        (
            Entity::BankAccount,
            "beneficiary_account=19036886612013",
            "19036886612013",
        ),
        (
            Entity::Phone,
            "gọi +84 (0) 912 345 678",
            "+84 (0) 912 345 678",
        ),
        (Entity::DateOfBirth, "NS 15/03/1985", "15/03/1985"),
        (Entity::DateOfBirth, "DOB: 15-Mar-1985", "15-Mar-1985"),
        (
            Entity::DateOfBirth,
            "Date of birth: March 15, 1985",
            "March 15, 1985",
        ),
    ] {
        assert_eq!(found(entity, text), [value], "{text}");
    }
}

#[test]
fn budgets_house_numbers_and_bare_years_are_not_birth_dates() {
    for text in [
        "ns nhà nước 2024",
        "sn 2024 vui vẻ",
        "NS: 500 triệu",
        "họp ngày 15-Mar-2024",
        "version of March 15, 2024",
    ] {
        assert!(found(Entity::DateOfBirth, text).is_empty(), "{text}");
    }
}

/// Log và phản hồi API thường là JSON đã thoát ký tự. Span vẫn chỉ vào văn bản gốc.
#[test]
fn json_escapes_do_not_hide_values() {
    let text = r#"{"msg":"Khách:\nNguyễn Văn An\nSĐT:\n0912345678\nNgày sinh:\t12/03/1984\r\nSTK\n19034477120013\nan@example.com"}"#;
    let got: Vec<_> = Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| text[f.start..f.end].to_string())
        .collect();
    assert_eq!(
        got,
        [
            "Nguyễn Văn An",
            "0912345678",
            "12/03/1984",
            "19034477120013",
            "an@example.com"
        ]
    );
    for text in [
        r#"{"ho_ten": "V\u00f5 Th\u1ecb H\u1ed3ng Nhung"}"#,
        r#"{"body": "{\"ho_ten\": \"V\\u00f5 Th\\u1ecb H\\u1ed3ng Nhung\"}"}"#,
    ] {
        let f = &Engine::default().analyze(text)[0];
        assert_eq!(f.entity, Entity::Person);
        assert!(
            f.text.starts_with("V\\") && f.text.ends_with("ng Nhung"),
            "{}",
            f.text
        );
    }
    assert!(
        Engine::default()
            .analyze(r"C:\temp\new\report_2024.txt")
            .is_empty()
    );
}
