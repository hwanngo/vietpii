//! Tên người gõ thường. Mọi tên ở đây đều bịa.

use vietpii::{Engine, Entity};

fn persons(text: &str) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| text[f.start..f.end].to_string())
        .collect()
}

#[test]
fn a_label_or_a_middle_name_stands_in_for_the_capitals() {
    for (text, name) in [
        ("họ tên: nguyễn văn an", "nguyễn văn an"),
        ("ho_ten=nguyen van an&x=1", "nguyen van an"),
        ("người nhận: phạm minh tuấn", "phạm minh tuấn"),
        ("em tên là lê thị thu nguyệt, sđt", "lê thị thu nguyệt"),
        ("tên em là phan quốc bảo ạ", "phan quốc bảo"),
        ("anh nguyễn văn an đã thanh toán", "nguyễn văn an"),
    ] {
        assert_eq!(persons(text), [name], "{text}");
    }
}

/// Phần lớn họ của người Việt cũng là từ thường.
#[test]
fn ordinary_words_that_look_like_a_name_are_left_alone() {
    for text in [
        "quản lý thị trường",
        "nguyên lý văn hóa",
        "khách hàng: lưu ý giữ hóa đơn",
        "bệnh nhân: cao huyết áp",
        "tên: lý do hoàn hàng",
        "ho ten: khong co",
        "du an do van phong lam",
        "bo phan van hanh",
        "đường nguyễn văn cừ",
        "trường thcs nguyễn văn trỗi",
    ] {
        assert_eq!(persons(text), [""; 0], "{text}");
    }
}
