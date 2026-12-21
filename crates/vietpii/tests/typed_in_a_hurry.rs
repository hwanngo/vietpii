//! Gõ vội: không dấu, viết dính, dấu ngăn lạ, viết hoa cả câu.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text.to_string()))
        .collect()
}

fn has(text: &str, entity: Entity, value: &str) {
    let got = found(text);
    assert!(
        got.iter().any(|(e, t)| *e == entity && t == value),
        "{text:?}: {got:?}"
    );
}

#[test]
fn a_street_typed_without_accents() {
    for (text, value) in [
        (
            "ship 12 duong nguyen trai, quan 1",
            "12 duong nguyen trai, quan 1",
        ),
        (
            "12 Duong Nguyen Trai, Ha Noi",
            "12 Duong Nguyen Trai, Ha Noi",
        ),
        (
            "nha o 69/6 duong dao thach, can tho",
            "69/6 duong dao thach, can tho",
        ),
        (
            "giao 200 duong nguyen thi minh khai, quan 3 nhe",
            "200 duong nguyen thi minh khai, quan 3",
        ),
        (
            "giao toi so 91 trieu thin, quan hoan kiem, ha noi",
            "so 91 trieu thin, quan hoan kiem, ha noi",
        ),
    ] {
        has(text, Entity::Address, value);
    }
    for t in [
        "mua 2 kg duong trang, quan 1 khong co",
        "gia 12 trieu dong, quan 1",
    ] {
        let got = found(t);
        assert!(got.is_empty(), "{t}: {got:?}");
    }
}

#[test]
fn numbers_glued_on_both_sides() {
    has("sđt0912345678zalo0987654321", Entity::Phone, "0912345678");
    has("sđt0912345678zalo0987654321", Entity::Phone, "0987654321");
    has("stk1903447712vcb", Entity::BankAccount, "1903447712");
    // Không có nhãn thì vẫn là một mã.
    assert!(found("ma don a1903447712vcb").is_empty());
}

#[test]
fn odd_separators_need_a_phone_label() {
    has("sđt 0912/345/678", Entity::Phone, "0912/345/678");
    has("sđt: 0912_345_678", Entity::Phone, "0912_345_678");
    assert!(found("mẫu 0912/345/678").is_empty());
}

#[test]
fn names_in_capitals_are_not_places() {
    has("Chào DUONG QUOC VINH", Entity::Person, "DUONG QUOC VINH");
    has(
        "DAM VINH TINH, CCCD 079184004418",
        Entity::Person,
        "DAM VINH TINH",
    );
}

#[test]
fn headings_are_not_people() {
    for t in [
        "LƯU Ý: không ghi chép",
        "HỒ SƠ SỐ 12 đã nộp",
        "KHONG DE LAI GHI CHU",
    ] {
        let got = found(t);
        assert!(got.is_empty(), "{t}: {got:?}");
    }
}
