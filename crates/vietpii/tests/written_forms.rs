//! Cùng một giá trị, những cách viết khác nhau mà con người vẫn dùng.

use vietpii::{Engine, Entity};

fn values(text: &str, entity: Entity) -> Vec<String> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| text[f.start..f.end].to_string())
        .collect()
}

#[test]
fn a_birth_date_is_masked_whole_however_it_is_written() {
    for v in [
        "15 tháng 3 năm 1985",
        "15 thang 03 nam 1985",
        "15/3/85",
        "15 / 03 / 1985",
        "15031985",
        "19850315",
    ] {
        assert_eq!(
            values(&format!("Ngày sinh: {v}."), Entity::DateOfBirth),
            [v]
        );
    }
    assert_eq!(
        values("ngày sinh: 1985-03-15T00:00:00Z", Entity::DateOfBirth),
        ["1985-03-15"]
    );
}

/// Từ khóa đã có giá trị của nó; ngày đứng sau thuộc về một sự kiện khác.
#[test]
fn a_later_event_does_not_inherit_the_birth_label() {
    for text in [
        "Ngày sinh: 15/03/1985, ngày cấp 01/02/2021",
        "Ngày sinh 15/03/1985 - CCCD cấp 10/05/2021",
        "sinh ngày 15/03/1985, vào làm 01/06/2015",
    ] {
        assert_eq!(values(text, Entity::DateOfBirth), ["15/03/1985"], "{text}");
    }
    assert_eq!(
        values(
            "Ngày sinh: 15/03/1985 (vợ: 20/10/1988)",
            Entity::DateOfBirth
        )
        .len(),
        2
    );
}

#[test]
fn a_date_without_the_label_stays_a_date() {
    for text in [
        "Hà Nội, ngày 15 tháng 3 năm 2026",
        "hạn 15/3/26",
        "ngày sinh chưa rõ, mã 15031985",
        "Ngày sinh: 45/3/85",
    ] {
        assert_eq!(values(text, Entity::DateOfBirth), [""; 0], "{text}");
    }
}

#[test]
fn a_phone_number_may_be_spread_out() {
    for v in ["0912 - 345 - 678", "0912  345  678", "028 - 3812 - 4477"] {
        assert_eq!(values(&format!("SĐT: {v}"), Entity::Phone), [v]);
    }
    for text in ["mở cửa 0800 - 1700", "từ 100 - 200 - 300", "0912 - 345 cái"] {
        assert_eq!(values(text, Entity::Phone), [""; 0], "{text}");
    }
}

#[test]
fn a_lowercase_passport_number_needs_its_label() {
    assert_eq!(values("hộ chiếu c1234567", Entity::Passport), ["c1234567"]);
    assert_eq!(values("commit c1234567", Entity::Passport), [""; 0]);
}

/// Biển xe máy in mã địa phương và seri cách nhau một dấu.
#[test]
fn a_motorbike_plate_is_read_the_way_it_is_printed() {
    for v in ["29-B1 123.45", "59-X3-456.78", "29-B1\n123.45"] {
        assert_eq!(values(v, Entity::LicensePlate), [v]);
    }
    assert_eq!(
        values("biển số 29-Y5 2345", Entity::LicensePlate),
        ["29-Y5 2345"]
    );
    for text in ["mục 12-A1 1234 trang", "mã 12-B2 100", "nhóm 30-A1 (2024)"] {
        assert_eq!(values(text, Entity::LicensePlate), [""; 0], "{text}");
    }
}

#[test]
fn a_bank_abbreviation_labels_an_account_but_not_a_transaction() {
    for text in ["VCB: 0071004567890", "ck vào 0071004567890 nhé"] {
        assert_eq!(values(text, Entity::BankAccount), ["0071004567890"]);
    }
    for text in ["mã GD VCB.2026122112345", "vcb 50.000.000đ"] {
        assert_eq!(values(text, Entity::BankAccount), [""; 0], "{text}");
    }
}

#[test]
fn a_space_beside_the_at_sign_does_not_hide_a_mailbox() {
    for v in ["mai.khuyen84 @gmail.com", "mai.khuyen84@ gmail.com"] {
        assert_eq!(values(v, Entity::Email), [v]);
    }
    for text in ["gặp @lan.anh nhé", "mua tại @ tiki.vn", "email @gmail.com"] {
        assert_eq!(values(text, Entity::Email), [""; 0], "{text}");
    }
}
