//! Địa chỉ gõ kiểu tin nhắn. Mọi địa chỉ ở đây đều bịa.

use vietpii::{Engine, Entity};

fn addresses(text: &str) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::Address)
        .map(|f| f.text)
        .collect()
}

/// Che `quận 1` mà để lộ `12 lê lợi` thì phần định danh nhất vẫn nằm đó.
#[test]
fn a_lowercase_street_and_its_number_are_part_of_the_address() {
    for a in [
        "12 lê lợi, quận 1, tp.hcm",
        "45/2a nguyễn trãi, p.7, q.5",
        "78 trần phú, hải châu, đà nẵng",
        "20 phan chu trinh, hoàn kiếm, hà nội",
        "so 83 chu thach, quan go vap, tp lao cai",
        "99 nguyen hue, tp hue",
    ] {
        assert_eq!(addresses(&format!("ship về {a}")), [a]);
    }
}

#[test]
fn a_street_with_one_district_is_an_address_not_a_person() {
    assert_eq!(addresses("123 Lê Lợi, Quận 1"), ["123 Lê Lợi, Quận 1"]);
    assert_eq!(
        addresses("số 69 Vi Giao, xã Lê Diên, quận Phan Thiết"),
        ["số 69 Vi Giao, xã Lê Diên, quận Phan Thiết"]
    );
}

#[test]
fn words_around_an_all_caps_address_stay_outside() {
    assert_eq!(
        addresses("SHIP VỀ ẤP 3, XÃ PHƯỚC KIỂN, HUYỆN NHÀ BÈ GIÚP EM"),
        ["ẤP 3, XÃ PHƯỚC KIỂN, HUYỆN NHÀ BÈ"]
    );
    assert_eq!(
        addresses("GIAO TỚI 15 HÙNG VƯƠNG, PHƯỜNG 2, NHA TRANG NHÉ"),
        ["15 HÙNG VƯƠNG, PHƯỜNG 2, NHA TRANG"]
    );
    assert_eq!(
        addresses("SHIP VỀ 20 PHAN CHU TRINH, HOÀN KIẾM, HÀ NỘI GIÚP EM"),
        ["20 PHAN CHU TRINH, HOÀN KIẾM, HÀ NỘI"]
    );
}

#[test]
fn a_quantity_or_a_year_is_not_a_house_number() {
    for (text, not_in) in [
        ("mua 12 cái áo, quận 1 có bán", "12"),
        ("Tết 2024 vừa qua, thành phố Đà Nẵng", "2024"),
        ("gồm 7 tổng, 62 xã", "7 tổng"),
        ("gồm 49 động, 15 huyện", "49"),
        ("Trường có 13 Khoa, 9 Phòng ban", "13"),
    ] {
        for a in addresses(text) {
            assert!(!a.contains(not_in), "{text}: {a}");
        }
    }
}
