//! Hai kết quả chồng nhau một phần: không phần nào của chúng được lộ ra.

use vietpii::{Engine, Entity, Finding, NerEngine, Operator};

fn redacted(text: &str) -> String {
    Engine::rules_only().redact(text, &Operator::default()).text
}

#[test]
fn the_loser_still_hides_the_part_nobody_else_covers() {
    for (text, exposed) in [
        (
            "SĐT 0912 345 678 đường Lê Lợi, phường Bến Nghé, quận 1",
            "Lê Lợi",
        ),
        (
            "Chuyển khoản qua MoMo số 0707 334 891 tên LUU GIA HUY, 56 Nguyễn Trãi, P.5, Q10",
            "Nguyễn Trãi",
        ),
        (
            "sinh ngày 15 tháng 03, 1985 số nhà 130, ấp An Phú, xã Tập Sơn, tỉnh Trà Vinh",
            "Tập Sơn",
        ),
        ("99 Nguyễn Huệ, TP Huế fd7a:115c:a1e0::1", "a1e0"),
        (
            "toạ độ -33.8688, 151.2093, 12 Le Loi, phuong 5, quan 3",
            "Le Loi",
        ),
    ] {
        let out = redacted(text);
        assert!(!out.contains(exposed), "{text:?} -> {out:?}");
    }
}

#[test]
fn a_passport_number_after_an_address_is_hidden_whole() {
    let out = redacted("Địa chỉ: 144B Đường Số 7, P. Hòa Thạnh, Q. Tân Phú, HỘ CHIẾU SỐ C 1234567");
    assert!(!out.contains("1234567"), "{out:?}");
}

/// Một model trả về đúng một đoạn, dù đoạn ấy sai.
struct Says(&'static str);

impl NerEngine for Says {
    fn predict(&self, text: &str) -> Vec<(Entity, usize, usize, f32)> {
        text.find(self.0)
            .map(|at| (Entity::Address, at, at + self.0.len(), 0.55))
            .into_iter()
            .collect()
    }

    fn name(&self) -> &'static str {
        "says"
    }
}

#[test]
fn a_model_cannot_uncover_what_the_rules_found() {
    let text = "Khách hàng Nguyễn Văn An 0912345678 cần hỗ trợ";
    let engine = Engine::builder()
        .ner(Says("Nguyễn Văn An 09123"))
        .build()
        .unwrap();
    let out = engine.redact(text, &Operator::default()).text;
    assert!(!out.contains("Nguyễn") && !out.contains("0912"), "{out:?}");
}

#[test]
fn a_phone_inside_an_email_is_hidden_when_only_phones_are_wanted() {
    let engine = Engine::builder()
        .entities([Entity::Phone, Entity::LicensePlate])
        .build()
        .unwrap();
    let out = engine.redact("zalo 0912345678@zalo.vn", &Operator::default());
    assert!(!out.text.contains("0912345678"), "{:?}", out.text);
}

#[test]
fn findings_of_another_text_do_not_panic() {
    let engine = Engine::rules_only();
    let found: Vec<Finding> = engine.analyze("Khách ê 0912345678");
    assert!(!found.is_empty());
    let other = "Khách êêêêêêêêêêêê";
    let out = engine.redact_findings(other, &found, &Operator::default());
    assert_eq!(out.restore(), other);
}
