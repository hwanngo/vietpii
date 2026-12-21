//! Biểu mẫu chép từ PDF hoặc bản quét. Mọi giá trị ở đây đều bịa.

use vietpii::{Engine, Entity};

fn found(entity: Entity, text: &str) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

/// Mặt trước thẻ căn cước: nhãn song ngữ, giá trị ở dòng dưới.
#[test]
fn a_place_of_origin_is_covered_from_its_first_level() {
    for (text, want) in [
        (
            "Quê quán: Phước Sơn, Tuy Phước, Bình Định",
            "Phước Sơn, Tuy Phước, Bình Định",
        ),
        (
            "Quê quán / Place of origin:\nPhước Sơn, Tuy Phước, Bình Định",
            "Phước Sơn, Tuy Phước, Bình Định",
        ),
        (
            "Nơi thường trú / Place of residence:\nKhu 3, Nhơn Phú, Quy Nhơn, Bình Định",
            "Khu 3, Nhơn Phú, Quy Nhơn, Bình Định",
        ),
    ] {
        assert_eq!(found(Entity::Address, text), [want], "{text}");
    }
}

#[test]
fn a_wide_gap_ends_a_name() {
    for (text, name) in [
        ("Họ tên: NGUYỄN THỊ LÀI    Tuổi: 71", "NGUYỄN THỊ LÀI"),
        ("Họ tên cha: Đàm Văn Thịnh  Năm sinh: 1961", "Đàm Văn Thịnh"),
        ("Họ tên: Đàm  Văn  Thịnh", "Đàm  Văn  Thịnh"),
    ] {
        assert_eq!(found(Entity::Person, text), [name], "{text}");
    }
}

#[test]
fn a_health_card_may_be_grouped_in_any_way_when_labelled() {
    for card in [
        "GD 4 95 9521008834",
        "GD 4 95 95 210 08834",
        "GD-4-95-9521008834",
    ] {
        assert_eq!(
            found(Entity::HealthInsurance, &format!("Số thẻ BHYT: {card}")),
            [card]
        );
        assert!(found(Entity::HealthInsurance, &format!("mã {card}")).is_empty());
    }
}

#[test]
fn space_aligned_columns_and_questions_label_birth_dates() {
    let mut table = "STT  Họ tên          Ngày sinh    SĐT".to_string();
    for i in 1..=15 {
        table += &format!("\n{i}    Lã Văn Quý       11/01/1979   0983110224");
    }
    assert_eq!(found(Entity::DateOfBirth, &table).len(), 15);
    assert_eq!(
        found(
            Entity::DateOfBirth,
            "Ngày sinh của mình là?\nKhách: 9/5/1990"
        ),
        ["9/5/1990"]
    );
}
