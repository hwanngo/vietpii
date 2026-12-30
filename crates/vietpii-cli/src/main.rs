//! CLI của vietpii.
//!
//! ```text
//! # xem engine tìm được gì
//! echo "Anh Nguyễn Văn An, CCCD 001199012345" | vietpii analyze
//!
//! # che, giữ bí danh nhất quán để gửi cho LLM
//! vietpii redact --operator pseudonymize ho-so.txt
//!
//! # cả một thư mục log, mỗi dòng một bản ghi JSON
//! vietpii redact --jsonl --field message logs.jsonl > logs.redacted.jsonl
//!
//! # khôi phục câu trả lời của LLM
//! vietpii restore --mapping mapping.json tra-loi.txt
//! ```

#![forbid(unsafe_code)]

use clap::{Parser, Subcommand, ValueEnum};
use serde_json::value::RawValue;
use std::io::{BufWriter, Read, Write};
use std::process::ExitCode;
use vietpii::{Engine, Entity, Finding, Mapping, Operator, Redaction};

#[derive(Parser)]
#[command(
    name = "vietpii",
    about = "Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt",
    long_about = "Công cụ kỹ thuật, KHÔNG phải tư vấn pháp lý. Dùng vietpii không tự làm hệ \
thống của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15.",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Chỉ bật những thực thể này (ví dụ: PHONE,EMAIL,NATIONAL_ID).
    #[arg(long, global = true, value_delimiter = ',')]
    entities: Option<Vec<String>>,

    /// Ngưỡng điểm, trong [0,1]. Thấp hơn = bắt nhiều hơn, báo thừa nhiều hơn.
    #[arg(long, global = true, default_value_t = vietpii::DEFAULT_THRESHOLD)]
    threshold: f32,

    /// Giá trị không bao giờ che (hotline, email hỗ trợ). Lặp lại được.
    #[arg(long = "allow", global = true)]
    allow: Vec<String>,

    /// Giải percent-encoding trước khi quét (`%20`, `%E1%BA%A7`).
    ///
    /// Dùng cho log, query string, dữ liệu form. Mặc định tắt vì `%` trong văn
    /// bản thường ("giảm 20%") là chuyện bình thường.
    #[arg(long, global = true)]
    decode_percent: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Liệt kê thực thể tìm được, không sửa văn bản.
    Analyze {
        /// File vào; bỏ qua để đọc stdin.
        input: Option<String>,
        /// Xuất JSON thay vì bảng cho người đọc.
        #[arg(long)]
        json: bool,
        /// Kèm phần giải thích điểm của từng kết quả.
        #[arg(long)]
        explain: bool,
    },
    /// Che PII và in văn bản đã che.
    Redact {
        /// File vào; bỏ qua để đọc stdin.
        input: Option<String>,
        /// Cách che.
        #[arg(long, value_enum, default_value_t = OperatorArg::Pseudonymize)]
        operator: OperatorArg,
        /// Khóa HMAC cho `hash`, hoặc để bí danh ổn định giữa các văn bản.
        ///
        /// Ai xem được danh sách tiến trình đều thấy khóa này; dùng `--key-file` để tránh.
        #[arg(long, conflicts_with = "key_file")]
        key: Option<String>,
        /// Đọc khóa HMAC từ file (bỏ dấu xuống dòng ở cuối).
        #[arg(long)]
        key_file: Option<String>,
        /// Số ký tự cuối giữ lại khi dùng `mask`.
        #[arg(long, default_value_t = 4)]
        keep_last: usize,
        /// Ghi bảng ánh xạ ra file JSON, để khôi phục về sau.
        #[arg(long)]
        mapping: Option<String>,
        /// Mỗi dòng vào là một object JSON; chỉ che trường `--field`.
        #[arg(long)]
        jsonl: bool,
        /// Tên trường cần che khi dùng `--jsonl`.
        #[arg(long, default_value = "text")]
        field: String,
    },
    /// Khôi phục văn bản từ bảng ánh xạ của lần che trước.
    Restore {
        /// File vào; bỏ qua để đọc stdin.
        input: Option<String>,
        /// File bảng ánh xạ do `redact --mapping` ghi ra.
        #[arg(long)]
        mapping: String,
    },
    /// In danh sách thực thể thư viện biết.
    Entities,
}

#[derive(Copy, Clone, PartialEq, Eq, ValueEnum)]
enum OperatorArg {
    /// `<PHONE>`
    Label,
    /// Xóa hẳn.
    Remove,
    /// `*******1234`
    Mask,
    /// `<PHONE:3f9a1c>`, cần `--key`.
    Hash,
    /// `<PHONE_1>`, bí danh nhất quán. Khôi phục được.
    Pseudonymize,
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("lỗi: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    if matches!(cli.command, Command::Entities) {
        println!("{:<18}{:<16}{:<11}MÔ TẢ", "NHÃN", "NHẠY CẢM", "MẶC ĐỊNH");
        for e in Entity::ALL {
            println!(
                "{:<18}{:<16}{:<11}{}",
                e.label(),
                match e.sensitivity() {
                    vietpii::Sensitivity::Sensitive => "nhạy cảm",
                    vietpii::Sensitivity::Basic => "cơ bản",
                    vietpii::Sensitivity::NotPersonal => "không phải PII",
                },
                if e.in_default_set() {
                    "che"
                } else {
                    "không che"
                },
                e.description()
            );
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut builder = Engine::builder()
        .threshold(cli.threshold)
        .decode_percent_encoding(cli.decode_percent);
    if let Some(list) = &cli.entities {
        let parsed: Result<Vec<Entity>, _> = list.iter().map(|s| s.parse::<Entity>()).collect();
        builder = builder.entities(parsed?);
    }
    if !cli.allow.is_empty() {
        builder = builder.allow_list(&cli.allow);
    }
    let engine = builder.build()?;

    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    match cli.command {
        Command::Entities => unreachable!("đã xử lý ở trên"),

        Command::Analyze {
            input,
            json,
            explain,
        } => {
            let text = read_input(input.as_deref())?;
            let found = engine.analyze(&text);
            if json {
                writeln!(out, "{}", serde_json::to_string_pretty(&found)?)?;
            } else {
                print_table(&mut out, &text, &found, explain)?;
            }
        }

        Command::Redact {
            input,
            operator,
            key,
            key_file,
            keep_last,
            mapping,
            jsonl,
            field,
        } => {
            let key = match key_file {
                Some(path) => Some(read_key(&path)?),
                None => key.map(String::into_bytes),
            };
            let op = build_operator(operator, key, keep_last)?;
            if jsonl {
                let text = read_input(input.as_deref())?;
                let mut all_mappings = Vec::new();
                let mut untouched = 0;
                let mut failed: Option<String> = None;
                for (n, line) in records(&text) {
                    let (redacted, found) = match redact_record(&engine, &op, line, &field) {
                        Ok(done) => done,
                        Err(e) => {
                            failed = Some(format!("dòng {}: {e}", n + 1));
                            break;
                        }
                    };
                    untouched += usize::from(found.is_none());
                    // Dòng không có gì để che vẫn giữ một chỗ: `restore` ghép theo dòng.
                    all_mappings.push(found.unwrap_or_default());
                    if let Err(e) = writeln!(out, "{redacted}") {
                        failed = Some(e.to_string());
                        break;
                    }
                }
                // Ghi trước khi báo lỗi: những dòng đã in ra phải còn khôi phục được.
                if let Some(path) = mapping {
                    write_private(&path, &serde_json::to_string_pretty(&all_mappings)?)?;
                }
                out.flush()?;
                if let Some(message) = failed {
                    return Err(message.into());
                }
                if untouched > 0 {
                    let total = all_mappings.len();
                    return Err(format!(
                        "{untouched}/{total} dòng không có trường chuỗi `{field}` nên KHÔNG được che"
                    )
                    .into());
                }
            } else {
                let text = read_input(input.as_deref())?;
                let r = engine.redact(&text, &op);
                write!(out, "{}", r.text)?;
                if !r.text.ends_with('\n') {
                    writeln!(out)?;
                }
                if let Some(path) = mapping {
                    write_private(&path, &serde_json::to_string_pretty(&r.mapping)?)?;
                }
                if !r.is_fully_reversible() {
                    eprintln!(
                        "lưu ý: operator đã chọn không khôi phục được; bảng ánh xạ chỉ để tra cứu"
                    );
                }
            }
        }

        Command::Restore { input, mapping } => {
            let text = read_input(input.as_deref())?;
            let raw = std::fs::read_to_string(&mapping)?;
            if let Ok(mapping) = serde_json::from_str::<Vec<Mapping>>(&raw) {
                write!(out, "{}", restorer(mapping).restore_in(&text))?;
                if !text.ends_with('\n') {
                    writeln!(out)?;
                }
            } else {
                // Của `--jsonl`: mỗi dòng một bảng, và `<PERSON_1>` ở hai dòng là hai người.
                let mappings: Vec<Vec<Mapping>> = serde_json::from_str(&raw)?;
                let lines = records(&text).count();
                if lines != mappings.len() {
                    return Err(format!(
                        "bảng ánh xạ có {} dòng còn văn bản có {lines}; `--jsonl` khôi phục theo \
                         từng dòng nên hai bên phải khớp",
                        mappings.len()
                    )
                    .into());
                }
                for ((_, line), mapping) in records(&text).zip(mappings) {
                    writeln!(out, "{}", restore_record(line, mapping)?)?;
                }
            }
        }
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

/// Các dòng có nội dung của một tệp JSONL, kèm số thứ tự.
fn records(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
}

/// Các cặp khóa–giá trị của một object JSON, giá trị giữ nguyên như đã viết.
struct Fields<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> serde::Deserialize<'de> for Fields<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Vec<(String, &'de RawValue)>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("một object JSON")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let mut fields = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    fields.push(entry);
                }
                Ok(fields)
            }
        }
        d.deserialize_map(V).map(Fields)
    }
}

/// Che trường `field` của một dòng; phần còn lại của dòng giữ nguyên từng byte.
///
/// `None` khi dòng không có trường ấy hoặc nó không phải chuỗi.
fn redact_record(
    engine: &Engine,
    op: &Operator,
    line: &str,
    field: &str,
) -> serde_json::Result<(String, Option<Vec<Mapping>>)> {
    let Fields(fields) = serde_json::from_str(line)?;
    let mut out = String::with_capacity(line.len());
    let mut done = 0;
    let mut mapping = None;
    for (_, value) in fields.iter().filter(|(k, _)| k == field) {
        let Some(text) = json_string(value.get()) else {
            continue;
        };
        let r = engine.redact(&text, op);
        // `value` mượn từ chính `line`, nên hiệu hai con trỏ là vị trí của nó.
        let at = value.get().as_ptr() as usize - line.as_ptr() as usize;
        out.push_str(&line[done..at]);
        out.push_str(&serde_json::to_string(&r.text)?);
        done = at + value.get().len();
        mapping.get_or_insert_with(Vec::new).extend(r.mapping);
    }
    out.push_str(&line[done..]);
    Ok((out, mapping))
}

/// Chuỗi trong một giá trị JSON, hoặc `None` nếu nó không phải chuỗi.
///
/// Log bị cắt giữa một emoji để lại nửa cặp surrogate (`\ud83d`), mà Rust không chứa được
/// nó. Phần còn lại của chuỗi vẫn có PII thật, nên nửa cặp ấy thành U+FFFD.
fn json_string(raw: &str) -> Option<String> {
    serde_json::from_str(raw)
        .or_else(|_| serde_json::from_str(&replace_lone_surrogates(raw)))
        .ok()
}

fn replace_lone_surrogates(raw: &str) -> String {
    let unit = |at: usize| {
        let hex = raw.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(hex, 16).ok()
    };
    let mut out = String::with_capacity(raw.len());
    let (mut done, mut at) = (0, 0);
    while let Some(off) = raw[at..].find('\\') {
        at += off;
        let skip = match unit(at) {
            Some(0xd800..=0xdbff) if matches!(unit(at + 6), Some(0xdc00..=0xdfff)) => 12,
            Some(0xd800..=0xdfff) => {
                out.push_str(&raw[done..at]);
                out.push('\u{fffd}');
                done = at + 6;
                6
            }
            // `\\` và `\"` phải đi cả cặp, nếu không ký tự sau bị đọc như một mã thoát mới.
            _ => 1 + raw[at + 1..].chars().next().map_or(0, char::len_utf8),
        };
        at += skip;
    }
    out.push_str(&raw[done..]);
    out
}

fn restorer(mapping: Vec<Mapping>) -> Redaction {
    Redaction {
        text: String::new(),
        mapping,
    }
}

/// Khôi phục một dòng. Trong JSON thì giá trị phải được thoát ký tự như mọi chuỗi khác.
fn restore_record(line: &str, mut mapping: Vec<Mapping>) -> serde_json::Result<String> {
    if serde_json::from_str::<&RawValue>(line).is_ok() {
        for m in &mut mapping {
            let quoted = serde_json::to_string(&m.original)?;
            m.original = quoted[1..quoted.len() - 1].to_string();
        }
    }
    Ok(restorer(mapping).restore_in(line))
}

fn build_operator(
    arg: OperatorArg,
    key: Option<Vec<u8>>,
    keep_last: usize,
) -> Result<Operator, Box<dyn std::error::Error>> {
    // `--key "$KHOA"` khi biến chưa đặt: băm với khóa rỗng thì ai cũng dò ngược được.
    if key.as_ref().is_some_and(Vec::is_empty) {
        return Err("khóa HMAC rỗng".into());
    }
    Ok(match arg {
        OperatorArg::Label => Operator::Label,
        OperatorArg::Remove => Operator::Remove,
        OperatorArg::Mask => Operator::Mask { keep_last, ch: '*' },
        OperatorArg::Hash => {
            let key = key.ok_or("`--operator hash` cần `--key-file` hoặc `--key`")?;
            Operator::Hash { key, len: 8 }
        }
        OperatorArg::Pseudonymize => Operator::Pseudonymize { key },
    })
}

fn read_key(path: &str) -> std::io::Result<Vec<u8>> {
    let mut key = std::fs::read(path)?;
    if key.ends_with(b"\n") {
        key.pop();
        if key.ends_with(b"\r") {
            key.pop();
        }
    }
    Ok(key)
}

/// Ghi bảng ánh xạ. Nó chứa toàn bộ giá trị gốc, nên chỉ chủ file được đọc.
fn write_private(path: &str, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // `mode` chỉ có tác dụng khi tạo mới; file có sẵn giữ quyền cũ.
    #[cfg(unix)]
    if file.metadata()?.is_file() {
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    }
    file.write_all(text.as_bytes())
}

fn read_input(path: Option<&str>) -> std::io::Result<String> {
    match path {
        Some("-") | None => {
            let mut s = String::new();
            std::io::stdin().lock().read_to_string(&mut s)?;
            Ok(s)
        }
        Some(p) => std::fs::read_to_string(p),
    }
}

fn print_table(
    out: &mut impl Write,
    text: &str,
    found: &[Finding],
    explain: bool,
) -> std::io::Result<()> {
    if found.is_empty() {
        writeln!(out, "không tìm thấy thực thể nào")?;
        return Ok(());
    }
    writeln!(
        out,
        "{:<18}{:>7}{:>7}{:>7}  GIÁ TRỊ",
        "THỰC THỂ", "ĐẦU", "CUỐI", "ĐIỂM"
    )?;
    // Kết quả đã sắp theo vị trí, nên đếm tiếp từ kết quả trước.
    let (mut line, mut counted) = (1, 0);
    for f in found {
        line += text[counted..f.start].matches('\n').count();
        counted = f.start;
        writeln!(
            out,
            "{:<18}{:>7}{:>7}{:>7.2}  {:?} (dòng {line})",
            f.entity.label(),
            f.start,
            f.end,
            f.score,
            f.text
        )?;
        if let Some(n) = &f.normalized {
            writeln!(out, "{:18}chuẩn hóa: {n}", "")?;
        }
        if explain {
            writeln!(out, "{:18}recognizer: {}", "", f.recognizer)?;
            for e in &f.explanation {
                writeln!(out, "{:18}  · {e}", "")?;
            }
        }
    }
    writeln!(out, "\n{} thực thể", found.len())?;
    Ok(())
}
