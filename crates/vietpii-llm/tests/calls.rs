//! Gọi qua socket thật trên loopback: nối tới đâu, đọc tới đâu, và lỗi có hiện ra không.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use vietpii::{Engine, NerEngine, Operator};
use vietpii_llm::{LlmNer, PrivateHttp, Transport, TransportError};

/// Server trả `status` và `content` cho một lần gọi, rồi giữ kết nối mở tới khi test xong.
fn server(status: &str, content: &str) -> (u16, mpsc::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = serde_json::json!({ "message": { "content": content } }).to_string();
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    let (done, wait) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut sock, _) = listener.accept().unwrap();
        let _ = sock.read(&mut [0u8; 64 * 1024]);
        let _ = sock.write_all(reply.as_bytes());
        let _ = wait.recv();
    });
    (port, done)
}

const HOA: &str = r#"{"findings":[{"type":"PERSON","text":"Hoa"}]}"#;

#[test]
fn localhost_reaches_a_server_that_only_listens_on_ipv4() {
    let (port, _open) = server("200 OK", HOA);
    let llm = LlmNer::new(PrivateHttp::loopback("localhost", port).unwrap(), "m");
    assert_eq!(
        llm.predict("Chị Hoa dặn").len(),
        1,
        "{:?}",
        llm.last_error()
    );
}

#[test]
fn a_connection_left_open_does_not_cost_the_answer() {
    let (port, _open) = server("200 OK", HOA);
    let http = PrivateHttp::loopback("127.0.0.1", port).unwrap();
    let llm = LlmNer::new(http.with_timeout(Duration::from_secs(5)), "m");
    let started = Instant::now();
    assert_eq!(
        llm.predict("Chị Hoa dặn").len(),
        1,
        "{:?}",
        llm.last_error()
    );
    assert!(started.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_failed_call_can_be_seen_and_does_not_leak() {
    let (port, _open) = server("500 Internal Server Error", "Chị Hoa dặn");
    let llm = LlmNer::new(PrivateHttp::loopback("127.0.0.1", port).unwrap(), "m");
    let last_error = llm.last_error();
    assert_eq!(last_error.get(), None);
    let engine = Engine::builder().ner(llm).build().unwrap();
    engine.analyze("Chị Hoa dặn");
    assert_eq!(
        last_error.get().as_deref(),
        Some("endpoint returned HTTP 500")
    );

    let (port, _open) = server("200 OK", "tôi không trả JSON");
    let llm = LlmNer::new(PrivateHttp::loopback("127.0.0.1", port).unwrap(), "m");
    llm.predict("Chị Hoa dặn");
    assert!(llm.last_error().get().is_some());
    // Văn bản rỗng không gọi model, nên không có gì hỏng.
    llm.predict("");
    assert_eq!(llm.last_error().get(), None);
}

struct Fixed(String);

impl Transport for Fixed {
    fn post_json(
        &self,
        _path: &str,
        _body: &str,
        _headers: &[(&str, &str)],
    ) -> Result<String, TransportError> {
        Ok(serde_json::json!({ "message": { "content": self.0 } }).to_string())
    }
}

/// Đoạn của model trùm lên một tên, rồi thua số điện thoại nó cắt ngang: cái tên không được
/// mất theo. Đây là lời hứa "model không dập được kết quả của luật".
#[test]
fn a_span_that_loses_does_not_take_the_rules_findings_with_it() {
    for (text, span, secret) in [
        (
            "Khách hàng Nguyễn Văn An 0912345678 cần hỗ trợ",
            "Nguyễn Văn An 09123",
            "Nguyễn Văn An",
        ),
        (
            "Bệnh nhân Trần Thị Mai, CCCD 001185123456",
            "Trần Thị Mai, CCCD 001185",
            "Trần Thị Mai",
        ),
        (
            "Địa chỉ: 12 Lê Lợi, phường Bến Nghé, Quận 1, TP HCM. SĐT 0912345678",
            "12 Lê Lợi, phường Bến Nghé, Quận 1, TP HCM. SĐT 0912",
            "12 Lê Lợi",
        ),
    ] {
        let reply = serde_json::json!({ "findings": [{ "type": "ADDRESS", "text": span }] });
        let engine = Engine::builder()
            .ner(LlmNer::new(Fixed(reply.to_string()), "m"))
            .build()
            .unwrap();
        let out = engine.redact(text, &Operator::Label).text;
        assert!(!out.contains(secret), "{out}");
        assert!(!out.contains("345678") && !out.contains("123456"), "{out}");
    }
}
