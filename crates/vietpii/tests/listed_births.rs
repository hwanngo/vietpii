//! Ngày sinh không có nhãn, đứng sát sau tên trong một danh sách.

use vietpii::{Engine, Entity};

fn births(text: &str) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::DateOfBirth)
        .map(|f| f.text)
        .collect()
}

#[test]
fn beside_an_identity_paper() {
    for (text, want) in [
        ("Tăng Khải Minh 04/04/2007 cccd 079207016385", "04/04/2007"),
        ("1. HOANG MINH CHAU - K0248817 - 17/06/1982", "17/06/1982"),
        ("Hồ Văn Thuyền 02/09/2001 023456789", "02/09/2001"),
        ("Lê Thị Thu Hà, 079185001234, 1985-03-15", "1985-03-15"),
    ] {
        assert_eq!(births(text), [want], "{text}");
    }
}

#[test]
fn after_a_family_relation() {
    let text = "Đăng ký giảm trừ gia cảnh\nNPT 1: Nguyễn Trần Gia Bảo - con - 13/05/2017 - MST 8729405163\n\
                NPT 2: Nguyễn Văn Ruộng - bố - 1/7/1951 - MST 8035629471";
    assert_eq!(births(text), ["13/05/2017", "1/7/1951"]);
}

#[test]
fn down_a_list_of_names() {
    let text = "Danh sách lớp 6A\n1. Bạch Gia Hưng - 02/03/2015\n\
                2. Cù Thị Hải Yến - 17/11/2015\n3. Đỗ Nhật Quang - 29/06/2015";
    assert_eq!(births(text), ["02/03/2015", "17/11/2015", "29/06/2015"]);
}

#[test]
fn other_dates_beside_a_name_stay() {
    for text in [
        "Bệnh nhân Giang Thiện Mộng Thìn, 64 tuổi, vào viện 05/04/2001, chi phí 3 triệu",
        "Audit: Liễu Gia Khắc truy cập hồ sơ 580876181767 từ 138.201.236.147 lúc 17/06/2017.",
        "Nguyễn Văn Hùng 12/03/2019 10:32: em gửi anh bản mới",
        "Người lập: Trần Thị Mai Khuyên - 05/12/2019",
        "Lê Thị Thu Hà, 079185001234, cấp ngày 12/03/2019",
        "Lê Thị Thu Hà - CCCD 079185001234 - hết hạn 12/03/2019",
        "Trần Thị Mai Khuyên 05/12/2019 0912345678 giao trong ngày",
        // Mới hai dòng thì chưa phải danh sách.
        "Danh sách lớp 6A\nBạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015",
        // Không rõ là ngày gì.
        "Bạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015\nĐỗ Nhật Quang - 29/06/2015",
        "Danh sách kết nạp\nBạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015\nĐỗ Nhật Quang - 29/06/2015",
        "Lịch họp phụ huynh lớp 6A\nBạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015\nĐỗ Nhật Quang - 29/06/2015",
        "Họ tên,CCCD,Ngày cấp\nLê Minh Tuấn,079185001234,12/03/2018",
        // Dòng trên nói đây là ngày khác.
        "Lịch trực\nBạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015\nĐỗ Nhật Quang - 29/06/2015",
        "Họ tên | Ngày vào làm\nBạch Gia Hưng | 02/03/2015\nCù Thị Hải Yến | 17/11/2015\nĐỗ Nhật Quang | 29/06/2015",
        "Đã ký:\nBạch Gia Hưng - 02/03/2015\nCù Thị Hải Yến - 17/11/2015\nĐỗ Nhật Quang - 29/06/2015",
    ] {
        assert_eq!(births(text), Vec::<String>::new(), "{text}");
    }
}
