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
    // Một dòng không có trường ấy: đầu ra vẫn đủ, nhưng mã thoát phải báo.
    assert!(!redacted.status.success());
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
    assert!(!some.status.success());
    assert_eq!(text(&some.stdout).lines().count(), 4);
    assert!(text(&some.stderr).contains("1/4"), "{}", text(&some.stderr));
    let none = run(&["redact", "--jsonl", "--field", "mesage"], RECORDS);
    assert!(!none.status.success());
    assert!(text(&none.stderr).contains("mesage"));
}

#[test]
fn half_an_emoji_does_not_stop_redaction() {
    let input = "{\"text\":\"SĐT 0912345678 \\ud83d \\\\ud83d \\ud83d\\ude00\"}\n";
    let out = run(&["redact", "--jsonl"], input);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["text"], "SĐT <PHONE_1> \u{fffd} \\ud83d \u{1f600}");
}

#[test]
fn a_bad_line_still_leaves_a_mapping_for_what_was_printed() {
    let path = mapping("bad-line");
    let map = path.to_str().unwrap();
    let input = "{\"text\":\"SĐT 0912345678\"}\nkhong-phai-json\n";
    let out = run(&["redact", "--jsonl", "--mapping", map], input);
    assert!(!out.status.success());
    let restored = run(&["restore", "--mapping", map], text(&out.stdout));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        text(&restored.stdout),
        input.lines().next().unwrap().to_owned() + "\n"
    );
}

#[test]
fn an_empty_key_is_rejected() {
    for op in ["hash", "pseudonymize"] {
        let out = run(&["redact", "--operator", op, "--key", ""], "SĐT 0912345678");
        assert!(!out.status.success());
        assert_eq!(text(&out.stdout), "");
    }
}

#[test]
fn a_key_file_gives_the_same_tag_as_the_key() {
    let path = mapping("key");
    std::fs::write(&path, "bi-mat\n").unwrap();
    let file = path.to_str().unwrap();
    let input = "SĐT 0912345678";
    let a = run(&["redact", "--operator", "hash", "--key-file", file], input);
    let b = run(&["redact", "--operator", "hash", "--key", "bi-mat"], input);
    std::fs::remove_file(&path).unwrap();
    assert!(a.status.success(), "{}", text(&a.stderr));
    assert_eq!(a.stdout, b.stdout);
}

#[cfg(unix)]
#[test]
fn only_the_owner_can_read_a_mapping() {
    use std::os::unix::fs::PermissionsExt;
    let path = mapping("private");
    // File có sẵn với quyền rộng cũng phải bị siết lại.
    std::fs::write(&path, "").unwrap();
    std::fs::set_permissions(&path, PermissionsExt::from_mode(0o644)).unwrap();
    let out = run(
        &["redact", "--mapping", path.to_str().unwrap()],
        "SĐT 0912345678",
    );
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    std::fs::remove_file(&path).unwrap();
    assert!(out.status.success());
    assert_eq!(mode & 0o777, 0o600);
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
