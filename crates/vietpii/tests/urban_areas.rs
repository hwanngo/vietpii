//! Khu đô thị viết tắt, và căn hộ đứng trước tên tòa nhà.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text))
        .collect()
}

#[test]
fn an_urban_area_is_an_address_not_a_person() {
    for (text, want) in [
        (
            "Giao về P1204 toà CT2 KĐT Văn Khê, La Khê, Hà Đông, HN",
            "P1204 toà CT2 KĐT Văn Khê, La Khê, Hà Đông, HN",
        ),
        ("KĐT Văn Phú, Hà Đông", "KĐT Văn Phú, Hà Đông"),
        (
            "giao tầng 12 tòa nhà Hoàng Gia, số 5 Duy Tân, Cầu Giấy, Hà Nội",
            "tầng 12 tòa nhà Hoàng Gia, số 5 Duy Tân, Cầu Giấy, Hà Nội",
        ),
    ] {
        assert_eq!(found(text), [(Entity::Address, want.to_string())], "{text}");
    }
}

#[test]
fn the_same_words_elsewhere_stay() {
    for text in [
        "Khu dân cư đã có điện từ hôm qua",
        "Tòa tuyên án lúc 15 giờ",
        "Họp ở tầng 3 nhé",
        "Dự án KĐT Hòa Bình 2 vừa được phê duyệt quy hoạch 1/500.",
        "Giá đất KĐT tăng 12% trong quý 2",
    ] {
        assert_eq!(found(text), [], "{text}");
    }
}
