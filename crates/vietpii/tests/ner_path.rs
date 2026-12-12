//! Đường ghép NER vào engine, kiểm bằng mô hình giả.
//!
//! Chưa có mô hình thật nào được fine-tune cho bộ nhãn của vietpii, nhưng phần
//! *ghép nối* thì kiểm được ngay: engine phải hợp kết quả của mô hình với kết
//! quả của luật, áp ngưỡng, và giải quyết chồng lấn giữa hai nguồn. Một
//! [`NerEngine`] giả cho phép khẳng định tất cả những điều đó mà không cần ONNX.

use vietpii::{Engine, Entity, NerEngine, Operator};

/// Mô hình giả: trả về đúng những span được dựng sẵn.
struct FakeNer {
    name: &'static str,
    out: Vec<(Entity, usize, usize, f32)>,
}

impl NerEngine for FakeNer {
    fn name(&self) -> &'static str {
        self.name
    }
    fn predict(&self, _text: &str) -> Vec<(Entity, usize, usize, f32)> {
        self.out.clone()
    }
}

fn engine_with(out: Vec<(Entity, usize, usize, f32)>) -> Engine {
    Engine::builder()
        .ner(FakeNer {
            name: "fake-ner",
            out,
        })
        .build()
        .unwrap()
}

#[test]
fn engine_reports_having_a_model() {
    let engine = engine_with(vec![]);
    assert!(engine.has_ner());
    assert!(engine.recognizer_names().contains(&"fake-ner"));
    assert!(!Engine::rules_only().has_ner());
}

#[test]
fn model_finds_a_name_the_dictionary_does_not_have() {
    // "Đỗ Thị Khuyên Nhẫn" — luật không có "Nhẫn" trong từ điển tên.
    let text = "Trao đổi với Đỗ Thị Khuyên Nhẫn về hợp đồng";
    let start = text.find("Đỗ").unwrap();
    let end = text.find(" về").unwrap();

    let engine = engine_with(vec![(Entity::Person, start, end, 0.93)]);
    let found = engine.analyze(text);
    assert!(
        found
            .iter()
            .any(|f| f.entity == Entity::Person && f.text == text[start..end]),
        "{found:?}"
    );
    assert_eq!(
        found
            .iter()
            .find(|f| f.entity == Entity::Person)
            .unwrap()
            .recognizer,
        "fake-ner"
    );
}

#[test]
fn rules_and_model_both_contribute() {
    let text = "Khách Đỗ Khuyên Nhẫn, SĐT 0912345678";
    let a = text.find("Đỗ").unwrap();
    let b = text.find(",").unwrap();
    let engine = engine_with(vec![(Entity::Person, a, b, 0.90)]);
    let labels: Vec<Entity> = engine.analyze(text).into_iter().map(|f| f.entity).collect();
    assert!(labels.contains(&Entity::Person), "{labels:?}");
    assert!(labels.contains(&Entity::Phone), "{labels:?}");
}

#[test]
fn threshold_applies_to_the_model_too() {
    let text = "Một câu không có gì đặc biệt cả";
    let out = vec![(Entity::Person, 4, 7, 0.20)];
    let loose = Engine::builder()
        .threshold(0.1)
        .ner(FakeNer {
            name: "fake-ner",
            out: out.clone(),
        })
        .build()
        .unwrap();
    assert_eq!(loose.analyze(text).len(), 1);

    let strict = Engine::builder()
        .threshold(0.8)
        .ner(FakeNer {
            name: "fake-ner",
            out,
        })
        .build()
        .unwrap();
    assert!(strict.analyze(text).is_empty(), "dưới ngưỡng thì phải bỏ");
}

#[test]
fn model_span_covering_a_rule_span_wins() {
    // Mô hình thấy cả địa chỉ, luật chỉ thấy tên đường: giữ span rộng hơn, nếu
    // không thì phần còn lại của địa chỉ bị lộ.
    let text = "Giao tới 25 Nguyễn Huệ, Quận 1, TP Hồ Chí Minh nhé";
    let a = text.find("25").unwrap();
    let b = text.find(" nhé").unwrap();
    let engine = engine_with(vec![(Entity::Address, a, b, 0.88)]);
    let found = engine.analyze(text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].entity, Entity::Address);
    assert_eq!(found[0].text, &text[a..b]);
}

#[test]
fn model_entities_must_still_be_enabled() {
    let text = "Trao đổi với Đỗ Khuyên Nhẫn";
    let a = text.find("Đỗ").unwrap();
    let engine = Engine::builder()
        .entities([Entity::Phone])
        .ner(FakeNer {
            name: "fake-ner",
            out: vec![(Entity::Person, a, text.len(), 0.95)],
        })
        .build()
        .unwrap();
    assert!(
        engine.analyze(text).is_empty(),
        "PERSON không bật thì không báo"
    );
}

#[test]
fn bad_spans_from_a_model_do_not_panic() {
    let text = "Nguyễn Văn An gọi 0912345678";
    let engine = engine_with(vec![
        // Span ngược, vượt độ dài, rỗng, lệch biên ký tự.
        (Entity::Person, 10, 3, 0.9),
        (Entity::Person, 0, 10_000, 0.9),
        (Entity::Person, 5, 5, 0.9),
        (Entity::Person, 4, 5, 0.9),
    ]);
    let found = engine.analyze(text);
    for f in &found {
        assert!(text.is_char_boundary(f.start), "{f:?}");
        assert!(text.is_char_boundary(f.end), "{f:?}");
        assert_eq!(&text[f.start..f.end], f.text);
    }
    // Và che/khôi phục vẫn chạy.
    let r = engine.redact(text, &Operator::Label);
    assert_eq!(r.restore(), text);
}

#[test]
fn allow_list_also_covers_model_results() {
    let text = "Liên hệ Nguyễn Văn An";
    let a = text.find("Nguyễn").unwrap();
    let engine = Engine::builder()
        .allow_list(["Nguyễn Văn An"])
        .ner(FakeNer {
            name: "fake-ner",
            out: vec![(Entity::Person, a, text.len(), 0.99)],
        })
        .build()
        .unwrap();
    assert!(
        engine.analyze(text).is_empty(),
        "giá trị trong allow-list thì không che"
    );
}
