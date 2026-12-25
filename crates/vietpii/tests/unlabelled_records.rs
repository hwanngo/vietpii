//! Số giấy tờ và địa chỉ mà nhãn đứng xa, viết tắt, hoặc không có.
//!
//! Mọi số ở đây là tự đặt.

use vietpii::{Engine, Entity};

#[track_caller]
fn finds(text: &str, entity: Entity, want: &str) {
    let found = Engine::rules_only().analyze(text);
    assert!(
        found.iter().any(|f| f.entity == entity && f.text == want),
        "{text}: {found:?}"
    );
}

#[track_caller]
fn clean(text: &str, entity: Entity) {
    let found = Engine::rules_only().analyze(text);
    assert!(
        !found.iter().any(|f| f.entity == entity),
        "{text}: {found:?}"
    );
}

#[test]
fn a_birth_year_between_a_name_and_a_number() {
    let text = "Đợt chi trả 01/2022 - đối tượng hưởng trợ cấp:\nLại Văn Thiện; 1953; 3497148411; xã Hợp Thành";
    finds(text, Entity::DateOfBirth, "1953");
    finds(text, Entity::SocialInsurance, "3497148411");
    finds(
        "Khám đoàn 12/03/2025\n11:42: Ninh Tuyết Vân, Nữ, 1963, BHYT TC3383823376333",
        Entity::DateOfBirth,
        "1963",
    );
}

#[test]
fn a_code_named_earlier_in_the_sentence() {
    finds(
        "tra giùm mã BHXH của Lê Phương Vui với, năm sinh 1998, hình như là 5837221511",
        Entity::SocialInsurance,
        "5837221511",
    );
    finds(
        "Mình bị cấp 2 mã số thuế: mã 8457 283 911 theo CMND cũ",
        Entity::PersonalTaxId,
        "8457 283 911",
    );
}

#[test]
fn a_licence_class_names_the_number() {
    finds(
        "bằng VN số 121111716722 hạng B2",
        Entity::DriverLicense,
        "121111716722",
    );
    clean("mã đơn 121111716722 hạng nhất", Entity::DriverLicense);
}

#[test]
fn old_and_new_passports_go_together() {
    finds(
        "Cấp lại hộ chiếu do bị rách: số cũ K5525211, số mới Q9605711",
        Entity::Passport,
        "Q9605711",
    );
}

#[test]
fn a_grouped_account_with_a_label() {
    finds(
        "tài khoản số 743 037 411, ngân hàng VPBank",
        Entity::BankAccount,
        "743 037 411",
    );
    clean(
        "nhận vào tài khoản 743.037.411 trong tháng",
        Entity::BankAccount,
    );
    clean("số tài khoản 12.000.000", Entity::BankAccount);
}

#[test]
fn motorbike_plates_in_any_case() {
    finds(
        "nộp phạt xe 67-ZB 930.11",
        Entity::LicensePlate,
        "67-ZB 930.11",
    );
    finds(
        "biển số: 83-g2 550.11",
        Entity::LicensePlate,
        "83-g2 550.11",
    );
    finds(
        "mất xe Honda Lead 38-D5 7511",
        Entity::LicensePlate,
        "38-D5 7511",
    );
    clean("phòng 12-a1 2024, mục 29 B1 12345", Entity::LicensePlate);
}

#[test]
fn a_hamlet_followed_by_place_names() {
    finds(
        "Quán ở ấp Phước Hưng, An Bình, Long Hồ, Vĩnh Long nha",
        Entity::Address,
        "ấp Phước Hưng, An Bình, Long Hồ, Vĩnh Long",
    );
    finds(
        "chủ xe trú tại: 195, thôn 5, Hiệp Thạnh, Đức Trọng, Lâm Đồng.",
        Entity::Address,
        "195, thôn 5, Hiệp Thạnh, Đức Trọng, Lâm Đồng",
    );
    clean(
        "gồm các ấp Nhiêu, Giao Nạp, Đại Quan, Giá Xuân, Côn Vũ, Hạ Mã",
        Entity::Address,
    );
    clean(
        "KIM VÂN KIỀU, BẢN TIẾNG PHÁP, XUÂN VIỆT, XUÂN PHÚC, PARIS",
        Entity::Address,
    );
}

#[test]
fn an_address_before_a_hardware_address() {
    finds(
        "arp 192.168.100.228 3C-05-3F-5E-DD-BA ARPA",
        Entity::IpAddress,
        "192.168.100.228",
    );
}

#[test]
fn a_grouped_identity_number_is_not_a_house_number() {
    let text = "Thẻ căn cước mang số 001 234 567 890 do Hà Nội cấp.";
    finds(text, Entity::NationalId, "001 234 567 890");
    clean(text, Entity::Address);
    finds(
        "CMND số 012 345 678 do CA Hà Nội cấp",
        Entity::OldIdCard,
        "012 345 678",
    );
}
