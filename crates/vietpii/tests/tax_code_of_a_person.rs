//! `MST` trơn đứng sau tên một người.

use vietpii::{Engine, Entity};

fn codes(text: &str) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::PersonalTaxId)
        .map(|f| f.text)
        .collect()
}

#[test]
fn a_bare_label_after_a_name() {
    for text in [
        "Người nộp: Diệp Bảo Ngọc - MST: 8401223675",
        "Từ Hải Yến - Kế toán - MST 8401223675",
        "Nguyễn Văn Ruộng - bố - 1/7/1951 - MST 8401223675",
        "Diệp Bảo Ngọc\nMST: 8401223675",
        "Em nhập MST 8401223675, ngày sinh 22/10/1966 thì báo sai",
        "CTV|MST|STK\nPHAN HAI DUYEN|8401223675|24042825849485",
        "UPDATE nv SET so_tk = '19038903176745', ma_so_thue = '8401223675'",
        "tên: nguyễn bích tâm\nmst: 8401223675\nbhxh: 0628289660",
        "Lê Minh Tuấn, sinh ngày 17-08-2019, mã số thuế 8401223675",
    ] {
        assert_eq!(codes(text), ["8401223675"], "{text}");
    }
}

#[test]
fn a_company_code_stays() {
    for text in [
        "Công ty TNHH Bình Minh, MST 8401223675",
        "Công ty TNHH Diệp Bảo Ngọc, MST 8401223675",
        "Diệp Bảo Ngọc - Giám đốc Công ty TNHH Bình Minh, MST 8401223675",
        "Đại diện: Diệp Bảo Ngọc, MST 0312447781",
        "Bên A: Diệp Bảo Ngọc; Bên B: Cty Bình Minh, MST 8401223675",
        "Công ty Bình Minh\nMST 8401223675",
        "Người ký: Diệp Bảo Ngọc, giám đốc\nMST 8401223675",
        "Tên | MST\nCông ty Bình Minh | 8401223675",
        "Diệp Bảo Ngọc - MST cũ của cửa hàng 8401223675",
        "Diệp Bảo Ngọc đặt đơn 8401223675",
        "Doanh nghiệp tư nhân Diệp Bảo Ngọc - MST 8401223675",
        "Hộ kinh doanh cà phê, chủ quán Diệp Bảo Ngọc, chi nhánh 2, MST 8401223675",
    ] {
        assert_eq!(codes(text), Vec::<String>::new(), "{text}");
    }
}

fn insurance(text: &str) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::SocialInsurance)
        .map(|f| f.text)
        .collect()
}

#[test]
fn a_member_code_under_an_insurance_heading() {
    let text = "Thu BHYT hộ gia đình tháng 8:\n+ Chu Minh Vĩ, mã số 7083773058, 530.000đ";
    assert_eq!(insurance(text), ["7083773058"]);
    for text in [
        "Danh sách nhận quà:\n+ Chu Minh Vĩ, mã số 7083773058",
        "Thu BHYT hộ gia đình tháng 8:\n+ Phiếu thu mã số 7083773058",
    ] {
        assert!(insurance(text).is_empty(), "{text}");
    }
}
