//! Danh sách cho phép: thả đúng giá trị đã khai, không thả ai khác.

use vietpii::{Engine, Entity};

fn masked(allow: &str, text: &str) -> Vec<String> {
    Engine::builder()
        .allow_list([allow])
        .build()
        .unwrap()
        .analyze(text)
        .into_iter()
        .map(|f| f.text)
        .collect()
}

#[test]
fn allowing_one_name_does_not_expose_another() {
    let text = "Bệnh nhân Nguyễn Văn Hưng và Nguyễn Văn Hùng";
    assert_eq!(masked("Nguyễn Văn Hùng", text), ["Nguyễn Văn Hưng"]);
    // Viết hoa, đặt dấu kiểu khác, hay gõ không dấu thì vẫn là tên đã khai.
    assert!(masked("Trần Thanh Hòa", "Ông TRẦN THANH HOÀ").is_empty());
    assert!(masked("Nguyễn Văn Hùng", "Khách hàng: Nguyen Van Hung").is_empty());
    // Khai không dấu thì không nói được là ai, nên khớp mọi cách bỏ dấu.
    assert!(masked("Nguyen Van Hung", text).is_empty());
}

#[test]
fn a_phone_number_is_allowed_however_it_is_written() {
    let text = "Gọi 0912.345.678, +84 912 345 678, (+84)912345678 hoặc 0987654321";
    for allow in ["0912 345 678", "+84 912 345 678", "0912345678"] {
        assert_eq!(masked(allow, text), ["0987654321"], "{allow}");
    }
}

#[test]
fn an_allowed_address_is_not_masked_piece_by_piece() {
    assert!(masked("12 Lê Lợi, Quận 1", "địa chỉ 12 Lê Lợi, Quận 1").is_empty());
    // Địa chỉ dài hơn là một địa chỉ khác.
    let got = masked("12 Lê Lợi, Quận 1", "địa chỉ 12 Lê Lợi, Quận 1, TP.HCM");
    assert_eq!(got, ["12 Lê Lợi, Quận 1, TP.HCM"]);
    let found = Engine::builder()
        .allow_list(["Lê Lợi"])
        .build()
        .unwrap()
        .analyze("địa chỉ 12 Lê Lợi, Quận 1");
    assert_eq!(found[0].entity, Entity::Address);
}
