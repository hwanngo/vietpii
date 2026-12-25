//! Cùng một thông tin nhưng viết theo những cách khác: nhãn tắt, ô bảng không có tên cột,
//! câu trả lời trong hội thoại, tên gõ thường. Mọi tên và số ở đây đều tự đặt.

use vietpii::{Engine, Entity};

fn found(entity: Entity, text: &str) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[track_caller]
fn each(entity: Entity, cases: &[(&str, &[&str])]) {
    for (text, want) in cases {
        assert_eq!(found(entity, text), *want, "{text}");
    }
}

#[test]
fn birth_dates_in_table_cells_and_beside_a_name() {
    each(
        Entity::DateOfBirth,
        &[
            ("Nguyễn Văn An,12/03/1985,Hà Nội", &["12/03/1985"]),
            ("Nguyễn Văn An | 1985 | Hà Nội", &["1985"]),
            (
                "1/ Nguyễn Văn An, 1985, công nhân\n2/ Trần Thị Bé, 1990, kế toán",
                &["1985", "1990"],
            ),
            ("bé Nguyễn Văn An (12/03/2020) tiêm mũi 2", &["12/03/2020"]),
            ("Bệnh nhân Nguyễn Văn An 1985 vào viện", &["1985"]),
        ],
    );
}

#[test]
fn birth_dates_answered_in_a_conversation_or_typed_in_short() {
    each(
        Entity::DateOfBirth,
        &[
            (
                "BOT: anh cho em xin ngày sinh ạ\nKH: 05/03/1988",
                &["05/03/1988"],
            ),
            (
                "hai cháu sinh 12/03/2015 và 05/07/2018",
                &["12/03/2015", "05/07/2018"],
            ),
            ("nsinh 5/3/1988", &["5/3/1988"]),
            ("sih năm 1988", &["1988"]),
            ("tôi tuổi Sửu, 1985", &["1985"]),
        ],
    );
}

#[test]
fn dates_that_are_not_births_stay_out() {
    for text in [
        "Hội đồng gồm Nguyễn Văn An, 12/03/2024",
        "Nguyễn Văn An ký 12/03/1999",
        "Người lập: Nguyễn Văn An - 12/03/1999",
        "(Trần Ngọc Thêm, 1999, tr. 12)",
        "(Nguyễn Văn An, 2015; Trần Thị Bé, 2018)",
        "BOT: anh muốn hẹn ngày nào ạ\nKH: 05/03/2026",
    ] {
        assert_eq!(
            found(Entity::DateOfBirth, text),
            Vec::<String>::new(),
            "{text}"
        );
    }
}

#[test]
fn numbers_under_short_or_informal_labels() {
    each(
        Entity::BankAccount,
        &[
            ("hoàn tiền về 0071000123456 mb", &["0071000123456"]),
            (
                "IBFT 0071000123456 NGUYEN VAN AN chuyen khoan",
                &["0071000123456"],
            ),
        ],
    );
    each(
        Entity::SocialInsurance,
        &[
            ("sổ BHXH số 7967889482 đóng tại quận 3", &["7967889482"]),
            ("BHTN: 7912345678", &["7912345678"]),
            (
                "SỔ BẢO HIỂM XÃ HỘI\nHọ và tên: Nguyễn Văn An\nMã số: 7912345678",
                &["7912345678"],
            ),
        ],
    );
    each(
        Entity::PersonalTaxId,
        &[("đăng ký giảm trừ cho mẹ, mst 8312345678", &["8312345678"])],
    );
}

#[test]
fn amounts_order_ids_and_goods_codes_are_not_personal() {
    for text in ["tổng cộng 7.240.000.000 đồng", "\"order_id\": 253560389"] {
        assert!(Engine::rules_only().analyze(text).is_empty(), "{text}");
    }
}

/// `LÝ DO`, `NÔNG NGHIỆP`: chữ đầu trùng một cái họ, viết hoa ở tiêu đề thì giống hệt tên.
#[test]
fn common_words_and_schools_are_not_people() {
    for text in [
        "LÝ DO KHÁM: ĐAU BỤNG",
        "TRIỆU CHỨNG: SỐT",
        "KẾT QUẢ: DƯƠNG TÍNH",
        "PHÁT TRIỂN NÔNG NGHIỆP BỀN VỮNG",
        "học sinh trường THPT Nguyễn Huệ",
        "trường Tiểu học Võ Thị Sáu",
    ] {
        assert_eq!(found(Entity::Person, text), Vec::<String>::new(), "{text}");
    }
}

/// Cũng những chữ ấy, nhưng có nhãn hay xưng hô thì là người.
#[test]
fn a_label_or_an_honorific_still_makes_them_people() {
    each(
        Entity::Person,
        &[
            ("Khách hàng: Đoàn Kết", &["Đoàn Kết"]),
            ("anh Dương Tính đến", &["Dương Tính"]),
            (
                "hợp đồng giữa Ninh Quốc Toàn và Hoa Hồng Hiếu",
                &["Ninh Quốc Toàn", "Hoa Hồng Hiếu"],
            ),
            (
                "Khách hàng NGHIÊM TRỌNG KHIÊM đặt hàng",
                &["NGHIÊM TRỌNG KHIÊM"],
            ),
            ("Vũ Trang Nhung ký nhận", &["Vũ Trang Nhung"]),
            ("giáo viên THCS Lê Văn Hùng", &["Lê Văn Hùng"]),
            ("Bà H Wen Ayŭn trú tại buôn", &["H Wen Ayŭn"]),
            ("trú tại X Ea Drăng, H Krông Năng", &[]),
        ],
    );
}
