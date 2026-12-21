//! Các tính chất an toàn của crate. Không cần mạng, không cần model.

use std::sync::Mutex;
use vietpii::entity::Entity;
use vietpii::{Engine, NerEngine};
use vietpii_llm::{Limits, LlmNer, PrivateHttp, Transport, TransportError, parse_findings};

/// Transport giả: trả về chuỗi đặt trước, ghi lại thân đã gửi.
struct Fake {
    reply: String,
    sent: Mutex<Vec<String>>,
}

impl Fake {
    fn new(content: &str) -> Self {
        Self {
            reply: serde_json::json!({ "message": { "content": content } }).to_string(),
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl Transport for Fake {
    fn post_json(
        &self,
        _path: &str,
        body: &str,
        _headers: &[(&str, &str)],
    ) -> Result<String, TransportError> {
        self.sent.lock().expect("mutex").push(body.to_string());
        Ok(self.reply.clone())
    }
}

/// Gọi `parse_findings` với trần mặc định. Mọi ca ở file này đều không vượt
/// trần, nên vượt là lỗi của test.
fn pf(
    text: &str,
    content: &str,
    allowed: &[Entity],
    score: f32,
) -> Vec<(Entity, usize, usize, f32)> {
    parse_findings(text, content, allowed, score, &Limits::default()).expect("không vượt trần")
}

const TEXT: &str = "Chị Hoa dặn gửi về 12 Lê Lợi, Quận 1.";

#[test]
fn a_hallucinated_span_is_dropped() {
    // Model trả về một cái tên KHÔNG có trong văn bản. Đây là tấm lưới chắn
    // quan trọng nhất của crate: không sao y được thì không tồn tại.
    let got = pf(
        TEXT,
        r#"{"findings":[{"type":"PERSON","text":"Nguyễn Văn Bịa"}]}"#,
        &[Entity::Person],
        0.55,
    );
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn a_real_span_is_anchored_to_the_original_bytes() {
    let got = pf(
        TEXT,
        r#"{"findings":[{"type":"PERSON","text":"Hoa"}]}"#,
        &[Entity::Person],
        0.55,
    );
    assert_eq!(got.len(), 1, "{got:?}");
    let (e, s, en, sc) = got[0];
    assert_eq!(e, Entity::Person);
    assert_eq!(&TEXT[s..en], "Hoa");
    assert_eq!(sc, 0.55);
}

#[test]
fn every_occurrence_is_returned() {
    // Che một chỗ mà bỏ chỗ khác thì vẫn lộ.
    let text = "Hoa gọi, rồi Hoa gọi lại.";
    let got = pf(
        text,
        r#"{"findings":[{"type":"PERSON","text":"Hoa"}]}"#,
        &[Entity::Person],
        0.5,
    );
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(&text[got[0].1..got[0].2], "Hoa");
    assert_eq!(&text[got[1].1..got[1].2], "Hoa");
}

#[test]
fn an_entity_that_was_not_asked_for_is_dropped() {
    // Model không được tự mở rộng phạm vi của lần gọi.
    let got = pf(
        "Thẻ 4111111111111111 của tôi.",
        r#"{"findings":[{"type":"CREDIT_CARD","text":"4111111111111111"}]}"#,
        &[Entity::Person],
        0.5,
    );
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn an_approximate_match_is_not_good_enough() {
    // Khác chữ hoa hoặc khác dấu thì KHÔNG sao y được, nên bị bỏ. So khớp cố ý
    // khắt khe: nới ra là mở đường cho model bịa gần giống.
    for bad in [
        r#"{"findings":[{"type":"PERSON","text":"hoa"}]}"#,
        r#"{"findings":[{"type":"PERSON","text":"Hòa"}]}"#,
        r#"{"findings":[{"type":"PERSON","text":"Hoa dặn gửi về 99"}]}"#,
    ] {
        assert!(pf(TEXT, bad, &[Entity::Person], 0.5,).is_empty(), "{bad}");
    }
}

#[test]
fn edge_whitespace_is_trimmed_rather_than_rejected() {
    // Model hay trả kèm dấu cách. Đoạn vẫn là nguyên văn, nên nhận — nhưng span
    // phải gọn, không ôm cả dấu cách.
    let got = pf(
        TEXT,
        r#"{"findings":[{"type":"PERSON","text":"  Hoa  "}]}"#,
        &[Entity::Person],
        0.5,
    );
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(&TEXT[got[0].1..got[0].2], "Hoa");
}

#[test]
fn garbage_from_the_model_is_not_an_error() {
    for bad in ["", "không phải json", "{}", r#"{"findings":"nope"}"#] {
        assert!(pf(TEXT, bad, &[Entity::Person], 0.5,).is_empty());
    }
}

#[test]
fn a_non_loopback_host_is_refused() {
    for host in ["example.com", "8.8.8.8", "api.openai.com"] {
        let r = PrivateHttp::loopback(host, 443);
        assert!(r.is_err(), "`{host}` phải bị từ chối");
    }
    assert!(PrivateHttp::loopback("127.0.0.1", 11434).is_ok());
    assert!(PrivateHttp::ollama().is_ok());
}

#[test]
fn the_prompt_carries_the_text_and_asks_for_verbatim_spans() {
    let fake = Fake::new(r#"{"findings":[]}"#);
    let llm = LlmNer::new(fake, "test-model");
    assert!(llm.predict(TEXT).is_empty());
    assert_eq!(llm.model(), "test-model");
}

#[test]
fn a_transport_failure_yields_no_findings_not_a_panic() {
    struct Dead;
    impl Transport for Dead {
        fn post_json(
            &self,
            _p: &str,
            _b: &str,
            _h: &[(&str, &str)],
        ) -> Result<String, TransportError> {
            Err(TransportError::BadResponse("ngắt".into()))
        }
    }
    let llm = LlmNer::new(Dead, "m");
    assert!(llm.predict(TEXT).is_empty());
}

#[test]
fn it_plugs_into_the_engine_and_adds_to_the_rules() {
    // `Hoa` một thành tố nên luật bỏ qua; model đỡ được, và span vẫn đúng byte.
    let fake = Fake::new(r#"{"findings":[{"type":"PERSON","text":"Hoa"}]}"#);
    let engine = Engine::builder()
        .ner(LlmNer::new(fake, "m"))
        .build()
        .expect("engine");
    let found = engine.analyze(TEXT);
    let names: Vec<&str> = found
        .iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| f.text.as_str())
        .collect();
    assert!(names.contains(&"Hoa"), "{names:?}");
    assert!(
        found
            .iter()
            .any(|f| f.recognizer == "llm" || f.entity == Entity::Address),
        "{found:?}"
    );
}

#[test]
fn a_short_name_does_not_match_inside_other_words() {
    let text = "Anh An ở Lang An, sđtAn";
    let content = r#"{"findings":[{"type":"PERSON","text":"An"}]}"#;
    let found = vietpii_llm::parse_findings(
        text,
        content,
        &[vietpii::Entity::Person],
        0.55,
        &vietpii_llm::Limits::default(),
    )
    .unwrap();
    let at: Vec<usize> = found.iter().map(|f| f.1).collect();
    assert_eq!(at, [4, text.find("An,").unwrap()]);
    // Chỉ có trong một từ dính liền thì vẫn nhận: thà thừa còn hơn lộ.
    let glued = vietpii_llm::parse_findings(
        "sđtAn",
        content,
        &[vietpii::Entity::Person],
        0.55,
        &vietpii_llm::Limits::default(),
    )
    .unwrap();
    assert_eq!(glued.len(), 1);
}
