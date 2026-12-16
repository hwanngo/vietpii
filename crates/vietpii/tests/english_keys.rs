//! Khóa tiếng Anh trong dữ liệu có cấu trúc.
//!
//! Bảng từ khóa ở `context.rs` viết bằng tiếng Việt, đúng cho văn xuôi. Nhưng
//! JSON và log của hệ thống Việt Nam thường đặt khóa bằng tiếng Anh, và khi ấy
//! nhãn duy nhất nói giá trị kia là gì lại nằm ngoài bảng:
//!
//! ```text
//! {"driver":{"name":"…","plate":"…","license":"790123456789"}}
//! DEBUG payload {"acc":"19036886612013","amt":5000000}
//! ```
//!
//! Chỉ thêm những khóa **đo được** là gây bỏ sót trên `eval/external`. `plate`
//! và `name` không có ở đây vì biển số và tên người đã được nhận bằng mẫu và từ
//! điển, không cần từ khóa.

use vietpii::{Engine, entity::Entity};

fn scores(text: &str, entity: Entity) -> Vec<f32> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.score)
        .collect()
}

fn best(text: &str, entity: Entity) -> f32 {
    scores(text, entity).into_iter().fold(0.0, f32::max)
}

#[test]
fn a_json_license_key_names_a_driver_licence() {
    let json =
        r#"{"driver":{"name":"Đoàn Minh Khoát","plate":"51H12345","license":"790123456789"}}"#;
    assert!(
        best(json, Entity::DriverLicense) >= 0.70,
        "khóa `license` phải đủ để nhận GPLX, được {}",
        best(json, Entity::DriverLicense)
    );
}

#[test]
fn a_log_acc_key_names_a_bank_account() {
    let line = r#"2026-12-04 03:18:07 DEBUG payload {"acc":"19036886612013","amt":5000000}"#;
    assert!(
        best(line, Entity::BankAccount) >= 0.60,
        "khóa `acc` phải đủ để nhận số tài khoản, được {}",
        best(line, Entity::BankAccount)
    );
}

#[test]
fn the_british_spelling_works_too() {
    // Mã nguồn dùng cả hai cách viết, lắm khi trong cùng một dự án.
    let json = r#"{"licence":"790123456789"}"#;
    assert!(best(json, Entity::DriverLicense) >= 0.70);
}

#[test]
fn snake_case_variants_come_along_for_free() {
    // Biến thể gạch dưới do `PATTERNS` ở `context.rs` sinh ra, không phải do
    // bảng này liệt kê.
    let json = r#"{"driver_license":"790123456789"}"#;
    assert!(best(json, Entity::DriverLicense) >= 0.70);
    let json = r#"{"bank_account":"19036886612013"}"#;
    assert!(best(json, Entity::BankAccount) >= 0.60);
}

#[test]
fn an_english_key_weighs_less_than_a_vietnamese_label() {
    // Chủ ý: `số tài khoản` là nhãn không thể hiểu khác, còn `account` trong văn
    // bản phần mềm còn có nghĩa "tài khoản người dùng". Tin ít hơn, nhưng vẫn
    // trên ngưỡng.
    let vi = best("so tai khoan 19036886612013", Entity::BankAccount);
    let en = best(r#"{"account":"19036886612013"}"#, Entity::BankAccount);
    assert!(en > 0.40, "khóa tiếng Anh vẫn phải qua ngưỡng, được {en}");
    assert!(
        en < vi,
        "nhưng phải nhẹ hơn nhãn tiếng Việt: {en} so với {vi}"
    );
}

#[test]
fn a_software_licence_line_is_not_a_driver_licence() {
    // Cái giá phải trả của khóa `license`: nó cũng là giấy phép phần mềm. Chặn
    // được là nhờ GPLX đòi đúng mười hai chữ số, không nhờ từ khóa.
    assert!(
        scores(
            "license MIT, xem tệp LICENSE để biết chi tiết",
            Entity::DriverLicense
        )
        .is_empty()
    );
    assert!(scores("license key 4471-0099-2231-8812", Entity::DriverLicense).is_empty());
}

#[test]
fn an_account_word_alone_invents_nothing() {
    // Từ khóa chỉ cộng điểm cho một dãy số đã có; nó không tự sinh ra thực thể.
    assert!(
        scores(
            "account suspended, vui lòng liên hệ tổng đài",
            Entity::BankAccount
        )
        .is_empty()
    );
}
