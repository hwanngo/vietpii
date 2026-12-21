//! Địa danh trong văn xuôi: tổ chức, ngày tháng, từ ghép, danh sách nơi chốn.

use vietpii::{Engine, Entity};

fn found(entity: Entity, text: &str) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[test]
fn organisations_compounds_and_lists_are_not_addresses() {
    for text in [
        "Bí thư Tỉnh ủy Cà Mau đã ký",
        "bộ sưu tập tôn vinh vẻ đẹp tinh tế",
        "bảo vệ Tổ quốc, cho hòa bình",
        "Boulleville là một xã thuộc tỉnh Eure",
        "đường mòn Hồ Chí Minh",
        "tại các địa phương Hà Nội, Nam Định, Thanh Hóa, Nghệ An",
    ] {
        assert!(found(Entity::Address, text).is_empty(), "{text}");
    }
}

#[test]
fn a_date_before_a_place_is_not_a_house_number() {
    assert_eq!(
        found(
            Entity::Address,
            "Sau năm 1975, huyện Xuân Lộc, tỉnh Đồng Nai đổi tên"
        ),
        ["huyện Xuân Lộc, tỉnh Đồng Nai"]
    );
}

#[test]
fn real_addresses_in_the_same_shapes_survive() {
    for a in [
        "số 171, đường Phan Đăng Lưu, quận Kiến An, Hải Phòng",
        "phường Trung Đô, thành phố Vinh, Nghệ An",
        "Dĩ An, Bình Dương",
    ] {
        assert_eq!(found(Entity::Address, &format!("em ở {a} ạ")), [a]);
    }
    assert_eq!(
        found(Entity::Address, "Địa chỉ: Hà Đông, Hà Nội, Việt Nam"),
        ["Hà Đông, Hà Nội, Việt Nam"]
    );
}

#[test]
fn dates_near_a_bank_name_are_not_accounts() {
    for text in [
        "Hai năm 1998-1999, ACB được cổ đông góp vốn",
        "Ngân hàng ACB công bố vào ngày 19.09.2012 thông tin",
    ] {
        assert!(found(Entity::BankAccount, text).is_empty(), "{text}");
    }
}
