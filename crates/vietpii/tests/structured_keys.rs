//! Nhãn viết dạng khóa có cấu trúc: `ngay_sinh=`, `so_so_bhxh=`.
//!
//! Query string, khóa JSON và tên cột log viết nhãn dính bằng gạch dưới. Cùng
//! chữ như văn xuôi, khác đúng dấu nối — nhưng bảng từ khóa chỉ có bản viết
//! cách, nên `ngay sinh 1985-03-15` được nhận còn `ngay_sinh=1985-03-15` thì
//! không. Thực thể nào **bắt buộc** có từ khóa đứng trước (`DATE_OF_BIRTH`,
//! `SOCIAL_INSURANCE`, `OLD_ID_CARD`) biến mất hẳn ở đúng loại dữ liệu rò rỉ
//! PII nhiều nhất.
//!
//! Những test này từng đỏ. Giữ lại để không ai vá ngược.

use vietpii::{Engine, entity::Entity};

fn values(e: &Engine, text: &str, entity: Entity) -> Vec<String> {
    e.analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

/// Hai cách viết cùng một nhãn phải cho cùng kết quả.
#[test]
fn snake_case_keys_boost_like_spaced_words() {
    let e = Engine::rules_only();
    for (spaced, snake, entity) in [
        (
            "ngay sinh 1985-03-15",
            "ngay_sinh=1985-03-15",
            Entity::DateOfBirth,
        ),
        (
            "so so bhxh 9412335566",
            "so_so_bhxh=9412335566",
            Entity::SocialInsurance,
        ),
        (
            "so dien thoai 0912345678",
            "so_dien_thoai=0912345678",
            Entity::Phone,
        ),
        (
            "can cuoc 079123456789",
            "can_cuoc=079123456789",
            Entity::NationalId,
        ),
    ] {
        let a = values(&e, spaced, entity);
        let b = values(&e, snake, entity);
        assert_eq!(
            a.len(),
            b.len(),
            "`{spaced}` cho {a:?} nhưng `{snake}` cho {b:?}"
        );
        assert!(!b.is_empty(), "`{snake}` không ra kết quả nào");
    }
}

/// Từ khóa một chữ vốn đã chạy; đừng làm hỏng nó.
#[test]
fn single_word_keys_still_work() {
    let e = Engine::rules_only();
    let got = values(&e, "cccd=079123456789", Entity::NationalId);
    assert_eq!(got.len(), 1, "{got:?}");
}

/// Biến thể gạch dưới vẫn phải tôn trọng biên từ: không khớp giữa lòng từ khác.
#[test]
fn a_longer_word_does_not_match_the_variant() {
    let e = Engine::rules_only();
    let got = values(&e, "xngay_sinhx 1985-03-15", Entity::DateOfBirth);
    assert!(got.is_empty(), "không được khớp giữa lòng từ: {got:?}");
}

/// Phần local của email dùng `_`; chuẩn hóa không được đụng vào nó.
#[test]
fn underscores_inside_an_email_survive() {
    let e = Engine::rules_only();
    let got = values(&e, "mai_khuyen84@example.com", Entity::Email);
    assert_eq!(got, vec!["mai_khuyen84@example.com".to_string()], "{got:?}");
}
