//! Tiêu đề, tên trường học, tỉ số, giờ tàu, ngày hết hạn: hình dạng của dữ liệu cá nhân mà
//! không phải của ai.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text))
        .collect()
}

#[track_caller]
fn clean(text: &str) {
    assert_eq!(found(text), [], "{text}");
}

#[track_caller]
fn only(text: &str, entity: Entity, want: &[&str]) {
    let got: Vec<_> = found(text)
        .into_iter()
        .filter(|(e, _)| *e == entity)
        .map(|(_, t)| t)
        .collect();
    assert_eq!(got, want, "{text}");
}

#[test]
fn headings_and_labels_are_not_people() {
    clean("DANH SÁCH LỚP 7A6");
    clean("DANH SÁCH CHI LƯƠNG THÁNG 1/2023");
    clean("Ma OTP: 528854, hieu luc 2 phut");
    clean("Các ông (bà) Chánh Văn phòng, Trưởng phòng Tổ chức");
    clean("TRUYỆN KIỀU. NXB VĂN HỌC, 2022");
    clean("Email nội bộ: do thay đổi nhà cung cấp, hóa đơn sẽ phát hành sau");
    clean("BI TU CHOI, THE KHONG KHOP NGAY SINH");
    only(
        "Ông Danh Sách Tươi, CCCD 001085012345",
        Entity::Person,
        &["Danh Sách Tươi"],
    );
}

#[test]
fn places_named_after_people_are_not_people() {
    clean("đang học Tiểu học Võ Thị Sáu.");
    clean("cựu sinh viên Đại học Tôn Đức Thắng, 2 năm kinh nghiệm");
    clean("Siêu thị điện máy Nguyễn Kim giảm giá");
    clean("tượng đài Quang Trung cao 15m");
    clean("vượt đèn đỏ tại nút Trần Nhân Tông.");
    clean("ATM ở Phạm Ngũ Lão nuốt thẻ của em");
    clean("Cúp điện các tuyến Hai Bà Trưng, Yên Ninh, Lê Thanh Nghị và lân cận.");
    only(
        "Hiệu trưởng Trần Văn Khoát ký",
        Entity::Person,
        &["Trần Văn Khoát"],
    );
    only(
        "học sinh trên tuyến Trần Văn Khoát",
        Entity::Person,
        &["Trần Văn Khoát"],
    );
}

#[test]
fn scores_timetables_and_counts_are_not_addresses() {
    clean("Vòng 14: Hà Nội FC 4-0 Hải Phòng, Nam Định 4-0 Bình Dương. Khán giả 2823 người.");
    clean("Tàu SE8 tới Nha Trang 8h31 hôm sau. Quãng đường 1.315 km.");
    clean("cả nước còn 34 tỉnh, thành phố, không còn cấp huyện. Bà Rịa - Vũng Tàu và một số tỉnh");
    only(
        "Địa chỉ: tổ 4-5 phường Hải Châu, Đà Nẵng",
        Entity::Address,
        &["tổ 4-5 phường Hải Châu, Đà Nẵng"],
    );
}

#[test]
fn other_dates_are_not_birth_dates() {
    only(
        "Date of birth 04/01/1967 / Sex M / Date of expiry 21/10/2022",
        Entity::DateOfBirth,
        &["04/01/1967"],
    );
    clean("Thu BHYT học sinh năm học 2024:");
}

#[test]
fn a_steel_bar_is_not_a_licence_plate() {
    clean("thép phi 17a139, bê tông mác 253");
    only("xe 17A-139.25", Entity::LicensePlate, &["17A-139.25"]);
}
