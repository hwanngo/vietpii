//! Test tích hợp trên văn bản giống thật.
//!
//! Những test này là hợp đồng với người dùng: chúng mô tả engine phải tìm được
//! gì trong một tài liệu cụ thể. Mỗi test lấy ví dụ từ một tình huống khác nhau,
//! vì cùng một thực thể cư xử khác nhau tùy ngữ cảnh.

use std::collections::BTreeSet;
use vietpii::{Engine, Entity, Operator};

fn labels(text: &str) -> BTreeSet<Entity> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .map(|f| f.entity)
        .collect()
}

fn values_of(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[test]
fn medical_record() {
    let doc = "\
PHIẾU KHÁM BỆNH
Họ và tên: NGUYỄN THỊ BÍCH HỢP
Ngày sinh: 12/04/1985
Số CCCD: 001185123456
Địa chỉ: số 45 đường Giải Phóng, phường Phương Mai, quận Đống Đa, Hà Nội
Điện thoại: 0912 345 678
Số hồ sơ: BV2026/04512
Chi phí: 2.450.000 đồng";

    let found = labels(doc);
    assert!(found.contains(&Entity::Person), "{found:?}");
    assert!(found.contains(&Entity::NationalId), "{found:?}");
    assert!(found.contains(&Entity::Address), "{found:?}");
    assert!(found.contains(&Entity::Phone), "{found:?}");

    // Số hồ sơ và chi phí KHÔNG được coi là PII.
    let all: Vec<String> = Engine::rules_only()
        .analyze(doc)
        .into_iter()
        .map(|f| f.text)
        .collect();
    assert!(
        !all.iter().any(|t| t.contains("2.450.000")),
        "số tiền bị nhận là PII: {all:?}"
    );
    assert!(
        !all.iter().any(|t| t.contains("04512")),
        "số hồ sơ bị nhận là PII: {all:?}"
    );
}

#[test]
fn chat_message_without_diacritics() {
    // Tin nhắn gõ không dấu là trường hợp phổ biến nhất trong dữ liệu chat thật.
    let doc = "anh oi em la Nguyen Van An, sdt em 0987654321, dia chi so 12 duong Le Loi, quan 1, tp ho chi minh";
    let found = labels(doc);
    assert!(found.contains(&Entity::Person), "{found:?}");
    assert!(found.contains(&Entity::Phone), "{found:?}");
    assert!(found.contains(&Entity::Address), "{found:?}");
}

#[test]
fn phone_written_every_way() {
    for raw in [
        "0912345678",
        "0912 345 678",
        "0912.345.678",
        "0912-345-678",
        "+84912345678",
        "+84 912 345 678",
        "0084912345678",
    ] {
        let doc = format!("Liên hệ số {raw} nhé");
        let got = values_of(&doc, Entity::Phone);
        assert_eq!(got.len(), 1, "{raw}: {got:?}");
        let normalized = Engine::rules_only()
            .analyze(&doc)
            .into_iter()
            .find(|f| f.entity == Entity::Phone)
            .and_then(|f| f.normalized);
        assert_eq!(normalized.as_deref(), Some("+84912345678"), "{raw}");
    }
}

#[test]
fn invoice_numbers_are_not_pii() {
    let doc = "\
Hóa đơn 883834167084 ngày 11/12/2026
Số lượng: 12 - Đơn giá: 1.250.000 đồng - Thành tiền: 15.000.000 đồng
Theo Quyết định số 2036/2017/QĐ-BTTTT
Phiên bản v1.2.3.4";
    let found = Engine::rules_only().analyze(doc);
    assert!(
        found.is_empty(),
        "không được coi số hóa đơn/số tiền là PII: {found:?}"
    );
}

#[test]
fn company_tax_id_is_not_redacted_by_default() {
    let doc = "Xuất hóa đơn cho Công ty TNHH ABC, MST 0101243150, xin cảm ơn";
    let found = Engine::rules_only().analyze(doc);
    assert!(
        !found.iter().any(|f| f.entity == Entity::PersonalTaxId),
        "MST doanh nghiệp không phải MST cá nhân: {found:?}"
    );
    assert!(
        !found.iter().any(|f| f.entity == Entity::Phone),
        "MST 10 số không được nhận là số điện thoại: {found:?}"
    );

    // Bật riêng thì vẫn nhận ra được.
    let engine = Engine::builder()
        .entities([Entity::CompanyTaxId])
        .build()
        .unwrap();
    let got = engine.analyze(doc);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].text, "0101243150");
}

#[test]
fn personal_tax_id_since_july_2025_is_the_national_id() {
    let doc = "Mã số thuế cá nhân của tôi là 001185123456";
    let found = Engine::rules_only().analyze(doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].entity, Entity::PersonalTaxId, "{found:?}");
}

#[test]
fn two_ids_on_one_line_get_the_nearer_label() {
    let doc = "Hồ sơ (CCCD 070302554870, MST 056213244521) đã nhận";
    let found = Engine::rules_only().analyze(doc);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0].entity, Entity::NationalId, "{found:?}");
    assert_eq!(found[0].text, "070302554870");
    assert_eq!(found[1].entity, Entity::PersonalTaxId, "{found:?}");
    assert_eq!(found[1].text, "056213244521");
}

#[test]
fn license_plate_formats() {
    for raw in [
        "30A-123.45",
        "30A-12345",
        "51F 12345",
        "29H1-234.56",
        "80NG-123.45",
    ] {
        let doc = format!("Xe biển số {raw} đã vào bãi");
        let got = values_of(&doc, Entity::LicensePlate);
        assert_eq!(got.len(), 1, "{raw}: {got:?}");
        assert_eq!(got[0], raw, "{raw}");
    }
}

#[test]
fn bank_card_needs_luhn_or_context() {
    // Số test công khai của tổ chức thẻ, qua được Luhn.
    let ok = "Thẻ 4111111111111111 hết hạn 12/28";
    assert_eq!(values_of(ok, Entity::BankCard).len(), 1);

    // Dãy 16 số không qua Luhn, không có ngữ cảnh thẻ: không báo.
    let no = "Mã lô 1234567890123456 đã nhập kho";
    assert!(values_of(no, Entity::BankCard).is_empty(), "{no}");
}

#[test]
fn old_id_card_requires_a_keyword() {
    assert_eq!(
        values_of("CMND 749058642 cấp tại Hà Nội", Entity::OldIdCard).len(),
        1
    );
    // Dãy 9 số không có từ khóa: quá dễ nhầm, không báo.
    assert!(values_of("Mã kho 749058642", Entity::OldIdCard).is_empty());
}

#[test]
fn llm_round_trip_keeps_people_apart() {
    let engine = Engine::rules_only();
    let prompt = "Anh Nguyễn Văn An chuyển cho chị Trần Thị Mai số 0912345678. \
                  Nguyễn Văn An đã xác nhận.";
    let out = engine.redact(prompt, &Operator::Pseudonymize { key: None });

    // Hai người khác nhau phải có hai bí danh khác nhau.
    assert!(out.text.contains("<PERSON_1>"), "{}", out.text);
    assert!(out.text.contains("<PERSON_2>"), "{}", out.text);
    // Cùng một người xuất hiện hai lần thì chỉ một bí danh.
    assert_eq!(out.text.matches("<PERSON_1>").count(), 2, "{}", out.text);

    // Câu trả lời của model được khôi phục về giá trị thật.
    let answer = "Đã chuyển giúp <PERSON_1> tới <PERSON_2> qua số <PHONE_1>.";
    let restored = out.restore_in(answer);
    assert!(restored.contains("Nguyễn Văn An"), "{restored}");
    assert!(restored.contains("Trần Thị Mai"), "{restored}");
    assert!(restored.contains("0912345678"), "{restored}");
    assert!(!restored.contains('<'), "còn sót nhãn: {restored}");
}

#[test]
fn hash_operator_is_stable_across_documents() {
    let engine = Engine::rules_only();
    let op = Operator::Hash {
        key: b"khoa-cua-toi".to_vec(),
        len: 8,
    };
    let a = engine.redact("SĐT 0912345678", &op);
    let b = engine.redact("Gọi 0912 345 678 giúp mình", &op);

    let tag = |t: &str| {
        let i = t.find("<PHONE:").expect(t);
        let j = t[i..].find('>').expect(t) + i + 1;
        t[i..j].to_string()
    };
    assert_eq!(
        tag(&a.text),
        tag(&b.text),
        "cùng số phải cho cùng mã băm: {} / {}",
        a.text,
        b.text
    );
}

#[test]
fn allow_list_protects_company_hotline() {
    let engine = Engine::builder()
        .allow_list(["1900 1234", "hotro@congty.vn"])
        .build()
        .unwrap();
    let doc = "Gọi hotline 19001234 hoặc hotro@congty.vn; khách là 0912345678";
    let found = engine.analyze(doc);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].text, "0912345678");
}

#[test]
fn threshold_trades_recall_for_precision() {
    let doc = "Mã tham chiếu 099070341886 ngày 11/12/2026";
    // Ngưỡng rất thấp: bắt cả dãy 12 số sai cấu trúc.
    let loose = Engine::builder().threshold(0.2).build().unwrap();
    assert!(!loose.analyze(doc).is_empty());
    // Ngưỡng mặc định: không bắt.
    assert!(Engine::rules_only().analyze(doc).is_empty());
}

#[test]
fn empty_and_pathological_inputs() {
    let engine = Engine::rules_only();
    for doc in [
        "",
        " ",
        "\n\n\n",
        "\u{0301}\u{0302}",
        "0",
        "a@",
        "+84",
        "...",
        "🙂🙂🙂",
    ] {
        let _ = engine.analyze(doc);
        let r = engine.redact(doc, &Operator::Label);
        assert_eq!(r.restore(), doc, "khôi phục sai với {doc:?}");
    }
}

#[test]
fn very_long_line_does_not_blow_up() {
    let engine = Engine::rules_only();
    let doc = "0912345678 ".repeat(20_000);
    let found = engine.analyze(&doc);
    assert_eq!(found.len(), 20_000);
}
