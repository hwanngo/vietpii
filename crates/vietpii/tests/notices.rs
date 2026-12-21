//! Cáo phó, đơn từ, mã đơn hàng, trường học.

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

fn lacks(text: &str, entity: Entity) {
    let got = found(text);
    assert!(got.iter().all(|(e, _)| *e != entity), "{text:?}: {got:?}");
}

#[test]
fn a_date_of_death_is_not_a_date_of_birth() {
    for t in [
        "Cụ bà Phan Thị Lựu, sinh năm 1938, đã từ trần lúc 4h20 ngày 9/11/2026",
        "ông mất ngày 9/11/2026, sinh năm 1938",
        "sinh năm 1938, tạ thế ngày 9/11/2026",
    ] {
        let dates: Vec<_> = found(t)
            .into_iter()
            .filter(|(e, _)| *e == Entity::DateOfBirth)
            .map(|(_, v)| v)
            .collect();
        assert_eq!(dates, ["1938"], "{t}");
    }
    has(
        "bà mất sớm, con gái sinh ngày 9/11/1996",
        Entity::DateOfBirth,
        "9/11/1996",
    );
}

#[test]
fn whole_house_numbers_and_blocks() {
    has(
        "ship 45/3/12 bùi quang là, p12, gò vấp",
        Entity::Address,
        "45/3/12 bùi quang là, p12, gò vấp",
    );
    has(
        "địa chỉ Khối 5, phường Lê Lợi, TP Vinh, Nghệ An",
        Entity::Address,
        "Khối 5, phường Lê Lợi, TP Vinh, Nghệ An",
    );
}

#[test]
fn codes_are_not_phones_or_identity_cards() {
    lacks("mã AT-0912345678, giảm còn 199k", Entity::Phone);
    lacks(
        "Hợp đồng TD-2025-77120 của Nguyễn Tấn Đạt",
        Entity::OldIdCard,
    );
    has("HUNG-0912345678", Entity::Phone, "0912345678");
    has("mã KH: Hùng, ĐT-0912345678", Entity::Phone, "0912345678");
}

#[test]
fn schools_shrines_and_restaurants_are_not_people() {
    for t in [
        "Trường THPT Nguyễn Thị Minh Khai và THCS Lê Quý Đôn",
        "ngã tư Miếu Ông Cù",
        "tại nhà hàng Tiệc cưới Kim Đô",
    ] {
        lacks(t, Entity::Person);
    }
    has("giáo viên THCS Lê Văn Hùng", Entity::Person, "Lê Văn Hùng");
    has(
        "Hiệu trưởng THPT Nguyễn Văn An",
        Entity::Person,
        "Nguyễn Văn An",
    );
}

#[test]
fn an_apostrophe_followed_by_a_space() {
    has("Học sinh H' Lan Niê, lớp 9B", Entity::Person, "H' Lan Niê");
}
