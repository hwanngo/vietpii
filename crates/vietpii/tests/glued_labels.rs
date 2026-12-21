//! Nhãn dán liền vào giá trị: `sđt0912345678`.
//!
//! Mọi giá trị ở đây đều bịa. Chúng chỉ đúng **dạng**.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, text[f.start..f.end].to_string()))
        .collect()
}

#[track_caller]
fn only(text: &str, entity: Entity, value: &str) {
    assert_eq!(found(text), [(entity, value.to_string())], "{text}");
}

#[test]
fn a_label_glued_to_its_value_is_a_boundary() {
    only("sđt0912345678", Entity::Phone, "0912345678");
    only("ZALO0987654321 nhé", Entity::Phone, "0987654321");
    only("CCCD079185001234", Entity::NationalId, "079185001234");
    only("cmnd079185001234", Entity::NationalId, "079185001234");
    only("cmnd023456789", Entity::OldIdCard, "023456789");
    only("stk19036886612013", Entity::BankAccount, "19036886612013");
    only("bhxh0122334455", Entity::SocialInsurance, "0122334455");
    only("gplx790123456789", Entity::DriverLicense, "790123456789");
    only("ngày sinh15/03/1985", Entity::DateOfBirth, "15/03/1985");
}

#[test]
fn a_glued_value_may_still_be_written_in_groups() {
    only("sđt0912 345 678", Entity::Phone, "0912 345 678");
    only("cccd079.185.001.234", Entity::NationalId, "079.185.001.234");
}

/// Đuôi dính chữ thì không có nhãn nào ở chỗ dính, nên phải có nhãn đứng trước
/// **và** giá trị tự kiểm được cấu trúc.
#[test]
fn a_word_glued_to_the_tail_needs_a_label_in_front() {
    only("sđt: 0912345678nhé", Entity::Phone, "0912345678");
    only("CCCD 079185001234cấp", Entity::NationalId, "079185001234");
    assert_eq!(found("0912345678nhé"), []);
    assert_eq!(found("tài khoản 50000000đồng"), []);
}

/// Không có nhãn thì chỗ chữ gặp số không chứng minh được gì: mục 33 của
/// `docs/verification.md`.
#[test]
fn letters_that_are_not_a_label_prove_nothing() {
    for text in [
        "SKU0912345678",
        "DH0912345678",
        "motel0912345678",
        "ticket079185001234",
        "sđt: 0912345678ab12",
        "sha 079185001234fe",
    ] {
        assert_eq!(found(text), [], "{text}");
    }
}

/// Nhãn trùng với một từ hay một thương hiệu, theo sau là một số ngắn.
#[test]
fn a_brand_followed_by_a_short_number_is_a_name() {
    for text in ["tel2000", "momo2026", "tk12", "DT100 200", "cake20261221"] {
        assert_eq!(found(text), [], "{text}");
    }
}

/// `DT` là mã đối tượng của thẻ BHYT, không phải "điện thoại" cho dãy số bên cạnh.
#[test]
fn a_glued_label_says_nothing_about_other_numbers() {
    let text = "DT4660123456789 0342027564";
    let with = Engine::default().analyze(text);
    let alone = Engine::default().analyze("0342027564");
    let phone = with.iter().find(|f| f.entity == Entity::Phone).unwrap();
    assert_eq!(phone.score, alone[0].score);
}
