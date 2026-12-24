//! Địa chỉ bắt đầu và kết thúc đúng chỗ: không nuốt tên người, số lượng hay câu đứng cạnh,
//! và không bỏ rơi số tầng, số căn, tên tòa nhà ở đầu.

use vietpii::{Engine, Entity};

fn found(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

fn check(cases: &[(&str, &[&str])]) {
    for (text, want) in cases {
        assert_eq!(found(text, Entity::Address), *want, "{text}");
    }
}

#[test]
fn what_follows_is_left_out() {
    check(&[
        (
            "giao thôn Tân Phú, xã Tân Liên, huyện Hướng Hóa, tỉnh Quảng Trị 540kg phân",
            &["thôn Tân Phú, xã Tân Liên, huyện Hướng Hóa, tỉnh Quảng Trị"],
        ),
        (
            "ấp 5, X. Đông Hòa Hiệp, H. Cái Bè, T. Tiền Giang, 60kg urê",
            &["ấp 5, X. Đông Hòa Hiệp, H. Cái Bè, T. Tiền Giang"],
        ),
        (
            "- số 349A Trần Cao Vân, P.Gò Vấp, TPHCM nha em, tới đầu ngõ gọi chị",
            &["số 349A Trần Cao Vân, P.Gò Vấp, TPHCM"],
        ),
        (
            "Dọn từ số 257A đường Trần Nhân Tông, P1, Vị Thanh, Hậu Giang qua thôn 3, xã Tân Hà, Lâm Đồng",
            &[
                "số 257A đường Trần Nhân Tông, P1, Vị Thanh, Hậu Giang",
                "thôn 3, xã Tân Hà, Lâm Đồng",
            ],
        ),
        (
            "thuong tru so 37 Quang Trung, P. 14, Q. 10, TP. Ho Chi Minh. Nay den o tro tai so nha 130, ap An Phu, X. Tap Son, T. Tra Vinh",
            &[
                "so 37 Quang Trung, P. 14, Q. 10, TP. Ho Chi Minh",
                "so nha 130, ap An Phu, X. Tap Son, T. Tra Vinh",
            ],
        ),
    ]);
}

#[test]
fn a_city_whose_name_holds_a_common_word_stays_whole() {
    check(&[(
        "nơi cư trú: 307 nguyễn văn cừ, phường phú cường, thành phố thủ dầu một, tỉnh bình dương; nghề nghiệp: kế toán",
        &["307 nguyễn văn cừ, phường phú cường, thành phố thủ dầu một, tỉnh bình dương"],
    )]);
}

#[test]
fn a_person_before_the_address_is_a_person() {
    let text = "1. Hộ bà Huỳnh Bích Hậu, Tổ 14, ấp 1A, xã Tập Sơn, tỉnh Trà Vinh, mức 35.900.000đ";
    assert_eq!(
        found(text, Entity::Address),
        ["Tổ 14, ấp 1A, xã Tập Sơn, tỉnh Trà Vinh"]
    );
    assert_eq!(found(text, Entity::Person), ["Huỳnh Bích Hậu"]);
    check(&[
        (
            "NV: Dạ Tổ 16, đội 6, X.Duy Trinh, H.Duy Xuyên, Quảng Nam đúng không ạ?",
            &["Tổ 16, đội 6, X.Duy Trinh, H.Duy Xuyên, Quảng Nam"],
        ),
        (
            "nguyen quan: xa phuoc loc, huyen tuy phuoc, tinh binh dinh",
            &["xa phuoc loc, huyen tuy phuoc, tinh binh dinh"],
        ),
        // Tên đường đứng đầu thì vẫn thuộc về địa chỉ.
        (
            "Địa chỉ: Nguyễn Văn Cừ, phường 4, quận 5, TP.HCM",
            &["Nguyễn Văn Cừ, phường 4, quận 5, TP.HCM"],
        ),
    ]);
}

#[test]
fn the_flat_and_the_building_belong_to_the_address() {
    for address in [
        "P.2408, chung cư Times City, 76 Nguyễn Khuyến, phường Lê Lợi, tỉnh Bình Định",
        "Tầng 13, tòa nhà Hoàng Long, 242 Trần Hưng Đạo, phường Suối Hoa, tỉnh Bắc Ninh",
        "can ho 2018, toa r3, chung cu samsora, 439 phan dinh phung, p.vinh phu, nghe an",
        "Căn 10.04, block C, chung cư Samsora, 379 Tân Kỳ Tân Quý, Phường Gia Định, TP.HCM",
        "Lô E22, khu dân cư Hồng Phát, P. Vĩnh Trại, TP. Lạng Sơn, T. Lạng Sơn",
        "159bis Nguyễn Văn Cừ, phường Quang Trung, thành phố Hải Dương, tỉnh Hải Dương",
        "số 22 kiệt 22 Ông Ích Khiêm, phường Mỹ Hải, Phan Rang - Tháp Chàm, Ninh Thuận",
        "317B Lê Thánh Tôn - phường 6 - thành phố Sóc Trăng - tỉnh Sóc Trăng",
        "Lầu 6, tòa nhà Viettel, số 42 Lê Thánh Tôn, P. Gia Định, TP. HCM",
        "Phòng 2904, lầu 29, tòa nhà CT9, P.Xuân Khánh, Q.Ninh Kiều, Cần Thơ",
    ] {
        let text = format!("Gửi hàng tới {address}");
        assert_eq!(found(&text, Entity::Address), [address], "{text}");
    }
}

#[test]
fn prose_is_not_pulled_in() {
    for text in [
        "Dự án Khu dân cư Hòa Bình 2 vừa được phê duyệt quy hoạch 1/500.",
        "Tòa nhà cao 13 tầng, có 4 phòng họp và 2 lô đất trống.",
        "Họp tại phòng 5, tầng 3 lúc 9h.",
    ] {
        check(&[(text, &[])]);
    }
    // `Phong` ở cuối một cái tên không phải là `phòng`.
    let text = "Nguyen Thanh Phong, 12 Le Loi, phuong 5, quan 3";
    assert_eq!(
        found(text, Entity::Address),
        ["12 Le Loi, phuong 5, quan 3"]
    );
}

#[test]
fn a_flat_word_in_a_sentence_does_not_reach_the_address() {
    for (before, address) in [
        (
            "cho thuê căn nhà tại ",
            "xóm Nà Sang, X. Chiềng Mung, H. Mai Sơn, T. Sơn La",
        ),
        ("trước số nhà của tôi, ", "thôn 10, X. Di Linh, Lâm Đồng"),
        (
            "nop ho so truc tiep tai ",
            "so 411A d. Truong Chinh, P. Sa Dec, Dong Thap",
        ),
        (
            "van phong ",
            "so 149B d. Le Duan, phuong Vo Thi Sau, quan 3, thanh pho Ho Chi Minh",
        ),
        (
            "thang máy số 6 tòa nhà tại ",
            "248A đ. Nguyễn Thái Học, P3, Bạc Liêu",
        ),
        (
            "đặt tại ",
            "số 412a đường đống đa, phường đình bảng, thành phố từ sơn, tỉnh bắc ninh",
        ),
    ] {
        let text = format!("{before}{address}");
        assert_eq!(found(&text, Entity::Address), [address], "{text}");
    }
    let text =
        "cccd số 060301752434 thường trú tổ 17, ấp bình hòa, xã đông hòa hiệp, tỉnh tiền giang";
    assert_eq!(found(text, Entity::NationalId), ["060301752434"]);
}

#[test]
fn a_house_number_and_a_named_street_are_enough() {
    check(&[
        (
            "chuyển qua 118 đường Lương Thế Vinh, Ngọc Hà, Hà Nội, đồ gồm tủ lạnh",
            &["118 đường Lương Thế Vinh, Ngọc Hà, Hà Nội"],
        ),
        ("nguyen quan: tam dao, phu tho", &["tam dao, phu tho"]),
    ]);
}
