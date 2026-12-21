//! Những gì bộ văn bản viết tay thứ bảy làm lộ ra: mục 72 của `docs/verification.md`.

use vietpii::{Engine, Entity};

fn found(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[test]
fn a_village_head_is_a_person() {
    let text = "Trưởng thôn Siu Bhơk cho biết cả thôn có 214 hộ";
    assert_eq!(found(text, Entity::Person), ["Siu Bhơk"]);
    assert!(found(text, Entity::Address).is_empty());
}

#[test]
fn a_name_that_signs_a_letter() {
    for text in ["Em cảm ơn, Ngọc Mai", "Trân trọng, Ngọc Mai"] {
        assert_eq!(found(text, Entity::Person), ["Ngọc Mai"], "{text}");
    }
    assert!(found("Hội viên Hội Hoàng gia", Entity::Person).is_empty());
}

#[test]
fn a_flat_number_before_the_house_number() {
    let text = "tháp V3, 25 Nguyễn Hữu Thọ, quận 7";
    assert_eq!(
        found(text, Entity::Address),
        ["V3, 25 Nguyễn Hữu Thọ, quận 7"]
    );
    assert!(found(text, Entity::Person).is_empty());
}

#[test]
fn eight_digit_passports_need_a_label() {
    assert_eq!(found("hộ chiếu P01234567", Entity::Passport), ["P01234567"]);
    assert!(found("mã vận đơn P01234567", Entity::Passport).is_empty());
}

#[test]
fn a_route_is_not_where_someone_lives() {
    for text in ["cao tốc Hà Nội - Hải Phòng", "chạy tuyến Hà Nội - Lào Cai"] {
        assert!(found(text, Entity::Address).is_empty(), "{text}");
    }
    let home = "Địa chỉ: Thanh Xuân - Hà Nội";
    assert_eq!(found(home, Entity::Address), ["Thanh Xuân - Hà Nội"]);
}
