//! Nhãn biểu mẫu không phải tên người, một nhãn ngày sinh chỉ có một giá trị, và mã đứng cạnh
//! tên ngân hàng không phải số tài khoản. Mọi dữ liệu ở đây là bịa.

use vietpii::{Engine, Entity};

fn found(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| text[f.start..f.end].to_string())
        .collect()
}

#[test]
fn plain_form_labels_are_not_people() {
    for text in [
        "HO CHIEU C8273505",
        "MA SO BHXH: 0275993379",
        "Ma GD FT9058613996",
        "NGHE NGHIEP: NONG DAN",
        "CHAN DOAN: DAI THAO DUONG TIP 2",
        "DANH SÁCH CHI LƯƠNG THÁNG 12/2020",
    ] {
        assert!(found(text, Entity::Person).is_empty(), "{text}");
    }
    assert_eq!(
        found("HO VA TEN: CU NGOC LY", Entity::Person),
        ["CU NGOC LY"]
    );
    assert_eq!(
        found("CHU TK DOAN VAN THUONG STK 0181003647290", Entity::Person),
        ["DOAN VAN THUONG"]
    );
}

#[test]
fn a_birth_label_covers_only_its_own_date() {
    for (text, want) in [
        (
            r#"{"dob":"14/08/1991","created_at":"2026-12-11 04:00:05"}"#,
            "14/08/1991",
        ),
        ("sinh năm 1985, học trường làng khóa 2014", "1985"),
        ("khai sinh ngày 1/10/2016, số 204 quyển 2021", "1/10/2016"),
        (
            "Tôi sinh năm 1986, ở quận 3. Ngày 28/11/2025 có người gọi",
            "1986",
        ),
    ] {
        assert_eq!(found(text, Entity::DateOfBirth), [want], "{text}");
    }
    assert_eq!(
        found("sinh năm: vợ 1990, chồng 1988", Entity::DateOfBirth),
        ["1990", "1988"]
    );
}

#[test]
fn births_without_a_plain_label() {
    for (text, want) in [
        ("cháu Đỗ Sinh, sinh 14/11/2014", "14/11/2014"),
        ("Ma Chi Tiep, Nam, 15/12/1994", "15/12/1994"),
        ("2) khách 30-08-1976 hộ chiếu C3186126", "30-08-1976"),
        ("hộ chiếu C3186126 | 30/03/1962 | VNM", "30/03/1962"),
        ("sinh tại Nghệ An ngày 14/03/1991", "14/03/1991"),
        ("Cụ Lê Văn Tư (1945 - 2019)", "1945"),
        ("tuổi: 34 (1990)", "1990"),
        ("BN Lê Thị Hoa, 34t (1991)", "1991"),
        ("Lê Thị Hoa/Nữ/1991", "1991"),
    ] {
        assert_eq!(found(text, Entity::DateOfBirth), [want], "{text}");
    }
    for text in [
        "hộ chiếu C3186126, 30/08/2020, còn hạn",
        "CMND 012345678 - 20/10/2005 - CA Hà Nội",
        "Tuyển sinh năm 2025",
        "sinh nhật công ty lần thứ 10 tổ chức 12/05/2024",
        "học sinh tại Huế năm 2020",
    ] {
        assert!(found(text, Entity::DateOfBirth).is_empty(), "{text}");
    }
}

#[test]
fn codes_beside_a_bank_are_not_accounts() {
    for text in [
        "mã GD 123456789012 VCB",
        "hóa đơn 0011001234567 thanh toán qua VCB",
    ] {
        assert!(found(text, Entity::BankAccount).is_empty(), "{text}");
    }
    assert_eq!(
        found(
            "bank_acc=826509594338&ref=134067183430",
            Entity::BankAccount
        ),
        ["826509594338"]
    );
    assert_eq!(
        found("LO VAN DON,41120726327902,VietinBank", Entity::BankAccount),
        ["41120726327902"]
    );
}

#[test]
fn a_student_code_column_is_not_a_passport() {
    let table = "MSSV\tHọ tên\tNgày sinh\nB6954037\tDoãn Tuyết Thúy\t12/12/2006\n";
    assert!(found(table, Entity::Passport).is_empty());
}
