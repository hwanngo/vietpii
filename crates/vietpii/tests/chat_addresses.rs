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

/// Phường viết liền số, hẻm có tên đường, và số điện thoại đứng ngay sau địa chỉ.
#[test]
fn alleys_and_glued_ward_numbers_are_addresses() {
    for (text, want) in [
        (
            "đc 56/12 Nguyễn Thượng Hiền P5 Bình Thạnh nhé",
            "56/12 Nguyễn Thượng Hiền P5 Bình Thạnh",
        ),
        ("ở hẻm 48 Trần Kế Xương không ạ", "hẻm 48 Trần Kế Xương"),
        (
            "Hồ Văn Thuyền144B Ngõ 32 Đường Số 7",
            "144B Ngõ 32 Đường Số 7",
        ),
        (
            "ở 285/7 Cách Mạng Tháng 8, P.12, Q.10 nhé",
            "285/7 Cách Mạng Tháng 8, P.12, Q.10",
        ),
        ("ở 40 Ba Tháng Hai, Q.10 nhé", "40 Ba Tháng Hai, Q.10"),
        ("ở P.12, Q.10, TP.HCM, 0283 868 1122", "P.12, Q.10, TP.HCM"),
    ] {
        assert_eq!(addresses(text), [want], "{text}");
    }
    for text in [
        "Giàn P3/P4 đã lắp",
        "doanh thu Q1 2026 tăng",
        "con Oppo F7 nửa",
    ] {
        assert!(addresses(text).is_empty(), "{text}");
    }
}

/// Nhãn đứng trước cả cụm, nên căn hộ và toà nhà cũng thuộc địa chỉ.
#[test]
fn a_label_reaches_back_to_the_flat_number() {
    let a = "Căn hộ B12-08, chung cư Park View, 15 Phạm Hùng, Mỹ Đình 2, Nam Từ Liêm, Hà Nội";
    assert_eq!(addresses(&format!("Địa chỉ liên hệ: {a}")), [a]);
    let found = Engine::default().analyze("Địa chỉ: Nguyễn Văn An, 12 Lê Lợi, quận 1");
    assert!(
        found.iter().any(|f| f.entity == Entity::Person),
        "{found:?}"
    );
}
