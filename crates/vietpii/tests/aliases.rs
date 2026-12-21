//! Bí danh: hai người khác nhau không bao giờ chung một nhãn, và khôi phục không
//! đụng tới chữ vốn có trong văn bản.

use vietpii::{Engine, Entity, Operator, Redaction};

fn pseudonyms(text: &str) -> Redaction {
    Engine::default().redact(text, &Operator::default())
}

fn labels(r: &Redaction, entity: Entity) -> Vec<&str> {
    r.mapping
        .iter()
        .filter(|m| m.entity == entity)
        .map(|m| m.placeholder.as_str())
        .collect()
}

#[test]
fn names_that_differ_only_in_accents_are_different_people() {
    let text = "Bệnh nhân Nguyễn Văn Hùng và Nguyễn Văn Hưng";
    for key in [None, Some(b"khoa".to_vec())] {
        let r = Engine::default().redact(text, &Operator::Pseudonymize { key });
        let l = labels(&r, Entity::Person);
        assert_eq!(l.len(), 2);
        assert_ne!(l[0], l[1]);
        assert_eq!(r.restore(), text);
    }
}

#[test]
fn one_name_typed_differently_is_one_person() {
    let r = pseudonyms("Ông Trần Thanh Hoà, tức TRẦN THANH HÒA. Khách hàng: Tran Thanh Hoa.");
    assert_eq!(labels(&r, Entity::Person), ["<PERSON_1>"; 3], "{r:?}");
}

#[test]
fn an_unaccented_name_joins_one_person_never_two() {
    let r = pseudonyms("Khách hàng: Le Van Dung. Người nhận: Lê Văn Dũng. Bảo lãnh: Lê Văn Dụng.");
    assert_eq!(
        labels(&r, Entity::Person),
        ["<PERSON_1>", "<PERSON_1>", "<PERSON_2>"]
    );
    // Đã có hai người thì tên không dấu không thuộc về ai.
    let r = pseudonyms("Người nhận: Lê Văn Dũng. Bảo lãnh: Lê Văn Dụng. Khách hàng: Le Van Dung.");
    assert_eq!(
        labels(&r, Entity::Person),
        ["<PERSON_1>", "<PERSON_2>", "<PERSON_3>"]
    );
}

#[test]
fn a_label_already_in_the_text_is_left_alone() {
    let text = "Mẫu <PERSON_1> gọi anh Nguyễn Văn Hùng, số 0912345678";
    let r = pseudonyms(text);
    assert_eq!(labels(&r, Entity::Person), ["<PERSON_2>"]);
    assert!(r.is_byte_exact());
    assert_eq!(r.restore(), text);

    // `Label` không đánh số được, nên phải nói thật là sẽ không khớp.
    let r = Engine::default().redact("Mẫu <PHONE>: 0912345678", &Operator::Label);
    assert!(!r.is_byte_exact());
}

#[test]
fn restoring_uses_the_first_spelling() {
    let mut text = String::from("Gọi 0912345678.");
    for i in 0..60 {
        text.push_str(&format!(" Gọi 0912 345 678, 09{:08}.", 31_000_000 + i));
    }
    let back = pseudonyms(&text).restore();
    assert_eq!(back.matches("0912345678").count(), 61);
}

#[test]
fn restoring_takes_time_in_proportion_to_length() {
    let time = |n: usize| {
        let mut text = String::new();
        for i in 0..n {
            text.push_str(&format!("Gọi 09{:08} nhé. ", 12_000_000 + i));
        }
        let r = pseudonyms(&text);
        (0..3)
            .map(|_| {
                let t = std::time::Instant::now();
                assert_eq!(r.restore(), text);
                t.elapsed()
            })
            .min()
            .unwrap()
    };
    let (small, large) = (time(1_000), time(8_000));
    assert!(large < small * 24, "{small:?} → {large:?}");
}
