//! `Chu`, `Ma` vừa là họ vừa trùng `chú`, `má`, `chủ`, `mã` khi bỏ dấu. Tên đều bịa.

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
fn a_surname_spelled_like_an_honorific_stays_in_the_name() {
    for name in [
        "Chu Song Tuyền",
        "Ma Thanh Đạt",
        "MA HUY TRIỂN",
        "Chu Manh Doanh",
    ] {
        assert_eq!(
            found(Entity::Person, &format!("Người nhận: {name}, hẹn mai")),
            [name]
        );
    }
}

#[test]
fn real_honorifics_are_still_left_out() {
    assert_eq!(found(Entity::Person, "Chú Mạnh Doanh ơi"), ["Mạnh Doanh"]);
    assert_eq!(
        found(Entity::Person, "Chu Nguyen Van An"),
        ["Nguyen Van An"]
    );
    assert_eq!(
        found(Entity::Person, "Người nhận: Ông Minh Tuấn"),
        ["Minh Tuấn"]
    );
}

#[test]
fn codes_and_cycles_are_not_people() {
    for text in [
        "Ma Don Hang: 12345",
        "Châu Đại Dương và Châu Nam Cực",
        "Ma So Thue: 0312345678",
        "Ma Nhan Vien NV001",
        "Chu Tai Khoan: Vietcombank",
        "Chu Kỳ Thanh Toán",
        "Ma Trận Quyền Hạn",
        "Đào Tạo Trực Tuyến",
        "Tôn Trọng Khách Hàng",
        "Tiết Kiệm Điện Năng",
        "Chu Trình Tuần Hoàn Nước",
    ] {
        assert!(found(Entity::Person, text).is_empty(), "{text}");
    }
}

/// Sai một chữ số kiểm tra thì mười bốn chữ số kia vẫn là của máy thật.
#[test]
fn a_labelled_imei_with_a_bad_check_digit_is_still_covered() {
    assert_eq!(
        found(Entity::DeviceId, "IMEI 490154203237519, màn vỡ"),
        ["490154203237519"]
    );
    assert!(found(Entity::DeviceId, "Mã lô 490154203237519").is_empty());
}

#[test]
fn a_representative_is_not_swallowed_by_the_address() {
    let text = "địa chỉ số 178 Ma Diệu, phường 10, Điện Biên, người đại diện Pho Phu Thong";
    assert_eq!(
        found(Entity::Address, text),
        ["số 178 Ma Diệu, phường 10, Điện Biên"]
    );
}

#[test]
fn surnames_that_open_a_compound_are_still_surnames() {
    for name in ["Đào Thái Sơn", "Tôn Trọng Nghĩa", "Âu Dương Khải Minh"] {
        assert_eq!(found(Entity::Person, &format!("Họ tên: {name}.")), [name]);
    }
}
