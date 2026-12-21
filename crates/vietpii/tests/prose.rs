//! Báo thừa tìm thấy khi quét văn xuôi thật (bài bách khoa, tài liệu kỹ thuật).
//! Hai bộ đo chính thức không có loại văn bản này.

use vietpii::{Engine, Entity};

fn found(text: &str, entity: Entity) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[test]
fn an_isbn_is_not_a_phone_number() {
    assert_eq!(found("Oxford, ISBN 0-19-852663-6.", Entity::Phone), [""; 0]);
    assert_eq!(found("ISBN: 0-521-64685-5", Entity::Phone), [""; 0]);
}

#[test]
fn countries_are_not_people() {
    for text in [
        "quân đội Hoa Kỳ rút lui",
        "vùng Thái Bình Dương",
        "sang Hà Lan học",
    ] {
        assert_eq!(found(text, Entity::Person), [""; 0], "{text}");
    }
    assert_eq!(found("Họ tên: Hà Lan", Entity::Person), ["Hà Lan"]);
    assert_eq!(
        found("anh Nguyễn Việt Nam", Entity::Person),
        ["Nguyễn Việt Nam"]
    );
}

#[test]
fn half_a_common_word_does_not_open_an_address() {
    assert_eq!(
        found("trên địa bàn xã Đoàn Kết, huyện Vân Đồn", Entity::Address),
        ["xã Đoàn Kết, huyện Vân Đồn"]
    );
    assert_eq!(
        found("xã Hội Sơn, huyện Anh Sơn", Entity::Address),
        ["xã Hội Sơn, huyện Anh Sơn"]
    );
    for text in [
        "việc quan trọng của tỉnh Quảng Ninh",
        "cơ quan công an tỉnh Quảng Ninh",
        "mang tính bản địa. Quảng Ninh có",
    ] {
        for a in found(text, Entity::Address) {
            assert!(!a.contains("quan") && !a.contains("bản"), "{text}: {a}");
        }
    }
    assert_eq!(
        found("12 duong Le Loi, quan 1, tp Ho Chi Minh", Entity::Address).len(),
        1
    );
}

#[test]
fn a_timestamp_or_an_international_phone_is_not_an_account() {
    let log = r#"2026-12-04 03:18:07 stk {"acc":"19036886612013"}"#;
    assert_eq!(found(log, Entity::BankAccount), ["19036886612013"]);
    assert_eq!(
        found("bank account +84912345678", Entity::Phone),
        ["+84912345678"]
    );
    assert_eq!(found("Trùng nguyên văn trong bài", Entity::Person), [""; 0]);
}

/// Cả một tỉnh thì không định danh ai; một quận trong câu "em ở …" thì có.
#[test]
fn a_province_alone_is_too_coarse_but_a_district_is_not() {
    for text in ["UBND tỉnh Cà Mau", "nhân dân thành phố Hà Nội"] {
        assert_eq!(found(text, Entity::Address), [""; 0], "{text}");
    }
    for (text, address) in [
        ("em ở quận Bình Thạnh nha", "quận Bình Thạnh"),
        ("Địa chỉ: tỉnh Cà Mau", "tỉnh Cà Mau"),
        (
            "trú tại xã Quế Phú, huyện Quế Sơn, tỉnh Quảng Nam",
            "xã Quế Phú, huyện Quế Sơn, tỉnh Quảng Nam",
        ),
    ] {
        assert_eq!(found(text, Entity::Address), [address], "{text}");
    }
}

#[test]
fn an_address_stops_where_the_sentence_goes_on() {
    assert_eq!(
        found(
            "nằm trên địa bàn quận Tân Bình, Thành phố Hồ Chí Minh, cách trung tâm Hà Nội",
            Entity::Address
        ),
        ["quận Tân Bình, Thành phố Hồ Chí Minh"]
    );
    assert_eq!(
        found(
            "tổ 6, hẻm 171 (trước đây là hẻm 302), khu phố 3A, phường Thạnh Lộc",
            Entity::Address
        )
        .len(),
        1
    );
}

#[test]
fn small_traps_from_the_news() {
    assert_eq!(
        found("Mùa Giáng sinh năm 2017", Entity::DateOfBirth),
        [""; 0]
    );
    assert_eq!(
        found(
            "sinh ngày 8-2-1925, mất tại Nha Trang ngày 19-12-1994",
            Entity::DateOfBirth
        ),
        ["8-2-1925"]
    );
    assert_eq!(found("September 18th 2005", Entity::LicensePlate), [""; 0]);
    assert_eq!(found("Phó Chủ tịch Quốc hội", Entity::Person), [""; 0]);
    assert_eq!(found("ISBN 0-7735-2326-X", Entity::OldIdCard), [""; 0]);
}

#[test]
fn titles_and_landmarks_are_not_people() {
    for text in [
        "Phó Bí thư Tỉnh ủy",
        "Phó Trưởng ban Tổ chức",
        "Trường Đại học Y Dược",
        "bên bờ sông Hoàng Hà",
        "thăm chùa Kim Sen",
        "Tết Nguyên Đán",
        "tại Dinh Độc Lập",
    ] {
        assert_eq!(found(text, Entity::Person), [""; 0], "{text}");
    }
    for (text, name) in [
        ("ca sĩ Hoàng Hà", "Hoàng Hà"),
        ("yêu cầu Nguyễn Văn An có mặt", "Nguyễn Văn An"),
        ("gia đình Nguyễn Văn An", "Nguyễn Văn An"),
        ("chua Nguyen Van An", "Nguyen Van An"),
        ("Phó Đức Phương", "Phó Đức Phương"),
        ("nghệ sĩ Y Moan Ênuôl", "Y Moan Ênuôl"),
    ] {
        assert_eq!(found(text, Entity::Person), [name], "{text}");
    }
}
