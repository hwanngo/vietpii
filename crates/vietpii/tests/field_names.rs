//! Tên trường trong JSON, log và cột cơ sở dữ liệu.
//!
//! Từ khóa hiếm khi đứng một mình ở đó: nó viết liền (`ngaySinh`), hoặc ghép
//! thêm chữ (`stk_nhan`). Phần ghép thêm có khi giữ nghĩa, có khi đổi hẳn nghĩa.

use vietpii::{Engine, Entity};

fn found(key: &str, value: &str) -> Vec<Entity> {
    Engine::default()
        .analyze(&format!("{{\"{key}\":\"{value}\"}}"))
        .into_iter()
        .map(|f| f.entity)
        .collect()
}

#[test]
fn a_keyword_written_as_a_field_name_still_labels() {
    for (key, value, entity) in [
        ("ngaySinh", "15/03/1985", Entity::DateOfBirth),
        ("customer_dob", "15/03/1985", Entity::DateOfBirth),
        ("birthDate", "1985-03-15", Entity::DateOfBirth),
        ("soTaiKhoan", "19036886612013", Entity::BankAccount),
        ("stk_nhan", "19036886612013", Entity::BankAccount),
        ("account_number", "19036886612013", Entity::BankAccount),
        ("ma_bhxh", "0122334455", Entity::SocialInsurance),
        ("driverLicense", "790123456789", Entity::DriverLicense),
        ("cmnd_cu", "023456789", Entity::OldIdCard),
        ("passportNo", "C1234567", Entity::Passport),
    ] {
        assert_eq!(found(key, value), [entity], "{key}");
    }
}

/// Cùng từ khóa, nhưng trường này chứa thứ khác.
#[test]
fn a_tail_that_changes_the_meaning_is_not_a_label() {
    for (key, value) in [
        ("tai_khoan_so_du", "150000000"),
        ("so_tai_khoan_active", "12000000"),
        ("bank_account_limit", "500000000"),
        ("account_balance", "50000000"),
        ("aws_account", "112233445566"),
        ("license_key", "790123456789"),
        ("ngay_sinh_cap_nhat", "21/12/2026"),
        ("dob_updated_at", "2026-12-21"),
        ("bhxh_muc_dong", "1200000000"),
        ("vnpay_txn_ref", "2026122112345678"),
        ("gplx_ngay_cap", "01/02/2021"),
    ] {
        assert_eq!(found(key, value), [], "{key}");
    }
}

/// Tiêu đề phải với tới hàng cuối của một bảng dài, không chỉ hai mươi tư hàng.
#[test]
fn a_long_pipe_table_keeps_its_header() {
    let mut text = String::from("| STT | Ngày sinh | GPLX |\n|---|---|---|");
    for _ in 0..60 {
        text.push_str("\n| x | 15/03/1985 | 790123456789 |");
    }
    assert_eq!(Engine::default().analyze(&text).len(), 120);
}
