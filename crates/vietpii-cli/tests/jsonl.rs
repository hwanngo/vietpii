//! Che rồi khôi phục một tệp JSONL qua dòng lệnh.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vietpii"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn mapping(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("vietpii-{}-{name}.json", std::process::id()))
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

const RECORDS: &str = r#"{"z":12345678901234567890123,"a":2.50,"message":"Anh Nguyễn Văn An gọi 0912345678"}
{"message":"Chị Trần Thị Bình gọi 0987654321"}
{"note":"không có trường ấy"}
{"message":"Khách \"VIP\": Hoàng Văn Em, 0944112233"}
"#;

#[test]
fn every_record_gets_its_own_person_back() {
    let path = mapping("round-trip");
    let map = path.to_str().unwrap();
    let args = ["redact", "--jsonl", "--field", "message", "--mapping", map];
    let redacted = run(&args, RECORDS);
    assert!(redacted.status.success());
    assert!(!text(&redacted.stdout).contains("Bình"));
    let restored = run(&["restore", "--mapping", map], text(&redacted.stdout));
    // Thiếu một dòng thì không biết dòng nào của ai: báo lỗi, đừng đoán.
    let shorter = text(&redacted.stdout).split_once('\n').unwrap().1;
    let misaligned = run(&["restore", "--mapping", map], shorter);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(text(&restored.stdout), RECORDS);
    assert!(!misaligned.status.success());
    assert_eq!(text(&misaligned.stdout), "");
}

#[test]
fn a_missing_field_is_reported() {
    let some = run(&["redact", "--jsonl", "--field", "message"], RECORDS);
    assert!(some.status.success());
    assert!(text(&some.stderr).contains("1/4"), "{}", text(&some.stderr));
    let none = run(&["redact", "--jsonl", "--field", "mesage"], RECORDS);
    assert!(!none.status.success());
    assert!(text(&none.stderr).contains("mesage"));
}

#[test]
fn a_long_table_does_not_recount_lines() {
    let input: String = (0..20_000)
        .map(|i| {
            format!(
                "Gọi 09{:08} nhé, máy bận thì nhắn tin lại.\n",
                12_000_000 + i
            )
        })
        .collect();
    let started = std::time::Instant::now();
    let out = run(&["analyze"], &input);
    assert!(text(&out.stdout).contains("(dòng 20000)"));
    assert!(started.elapsed().as_secs() < 5);
}
