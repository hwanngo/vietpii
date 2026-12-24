//! Tọa độ viết cho người đọc, không phải cho máy.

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
fn a_pair_however_it_is_separated() {
    for (text, x, y) in [
        (
            "Vĩ độ 12.2027785 | Kinh độ 109.1795512",
            "12.2027785",
            "109.1795512",
        ),
        (
            "tọa độ (22.41132 độ vĩ Bắc, 103.89461 độ kinh Đông)",
            "22.41132",
            "103.89461",
        ),
        (
            "tọa độ 10.826888 / 106.708147, cao 29m",
            "10.826888",
            "106.708147",
        ),
        ("toạ độ 21,4005 103,0063, có mặt 7h", "21,4005", "103,0063"),
        (
            "Vị trí 16,4445445,107,6613612. Nhà ở",
            "16,4445445",
            "107,6613612",
        ),
        (
            "ghim 13.8156706 109.1505857. Ai đi",
            "13.8156706",
            "109.1505857",
        ),
        (
            "B 21°02'09.7\"N, L 105°54'29.1\"E. Mốc",
            "21°02'09.7\"N",
            "105°54'29.1\"E",
        ),
        (
            "(10°17'49.5\"N; 104°02'35.2\"E), độ sâu",
            "10°17'49.5\"N",
            "104°02'35.2\"E",
        ),
    ] {
        assert_eq!(found(text, Entity::GeoLocation), [x, y], "{text}");
    }
}

#[test]
fn other_decimals_stay() {
    for text in [
        "Sản lượng 12.2027 tấn, doanh thu 109.1795 triệu",
        "Tỷ giá 12,2027 và 109,1795",
        "Giá 12.500 - 109.500 đồng",
        "phiên bản 12.2027.3 / 109.1795.1",
        "Góc 35°12'10\" và 40°10'20\"",
        "12.2027 | 45.1795 | 109.1111",
        "Độ lún 12.2027 | 109.1795",
    ] {
        assert_eq!(
            found(text, Entity::GeoLocation),
            Vec::<String>::new(),
            "{text}"
        );
    }
}

#[test]
fn a_health_card_split_into_groups() {
    for (text, want) in [
        (
            "có thẻ CN 3 37 3724258290 thì có được giảm",
            "CN 3 37 3724258290",
        ),
        ("bhyt mẹ tc3 80 8013 606 989", "tc3 80 8013 606 989"),
        ("thẻ cũ TE112 12222 45981", "TE112 12222 45981"),
    ] {
        assert_eq!(found(text, Entity::HealthInsurance), [want], "{text}");
        assert!(found(text, Entity::SocialInsurance).is_empty(), "{text}");
    }
    assert!(found("mã thẻ ZZ 3 37 3724258290", Entity::HealthInsurance).is_empty());
}

#[test]
fn a_flat_keeps_its_label() {
    let text = "Địa chỉ: Căn hộ 2118, tòa R2, chung cư Samsora, 249 Phạm Ngũ Lão, P. Mộ Lao";
    assert_eq!(found(text, Entity::Address), [&text["Địa chỉ: ".len()..]]);
}
