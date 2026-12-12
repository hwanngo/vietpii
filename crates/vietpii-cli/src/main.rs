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
use std::io::{BufWriter, Read, Write};
use std::process::ExitCode;
use vietpii::{Engine, Entity, Finding, Operator, Redaction};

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
        #[arg(long)]
        key: Option<String>,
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
            keep_last,
            mapping,
            jsonl,
            field,
        } => {
            let op = build_operator(operator, key.as_deref(), keep_last)?;
            if jsonl {
                let text = read_input(input.as_deref())?;
                let mut all_mappings = Vec::new();
                for line in text.lines() {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let mut v: serde_json::Value = serde_json::from_str(line)?;
                    if let Some(s) = v.get(&field).and_then(|x| x.as_str()) {
                        let r = engine.redact(s, &op);
                        v[&field] = serde_json::Value::String(r.text);
                        all_mappings.push(r.mapping);
                    }
                    writeln!(out, "{v}")?;
                }
                if let Some(path) = mapping {
                    std::fs::write(path, serde_json::to_string_pretty(&all_mappings)?)?;
                }
            } else {
                let text = read_input(input.as_deref())?;
                let r = engine.redact(&text, &op);
                write!(out, "{}", r.text)?;
                if !r.text.ends_with('\n') {
                    writeln!(out)?;
                }
                if let Some(path) = mapping {
                    std::fs::write(path, serde_json::to_string_pretty(&r.mapping)?)?;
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
            let mapping: Vec<vietpii::Mapping> = serde_json::from_str(&raw).or_else(|_| {
                serde_json::from_str::<Vec<Vec<vietpii::Mapping>>>(&raw)
                    .map(|v| v.into_iter().flatten().collect())
            })?;
            let r = Redaction {
                text: String::new(),
                mapping,
            };
            write!(out, "{}", r.restore_in(&text))?;
            if !text.ends_with('\n') {
                writeln!(out)?;
            }
        }
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn build_operator(
    arg: OperatorArg,
    key: Option<&str>,
    keep_last: usize,
) -> Result<Operator, Box<dyn std::error::Error>> {
    Ok(match arg {
        OperatorArg::Label => Operator::Label,
        OperatorArg::Remove => Operator::Remove,
        OperatorArg::Mask => Operator::Mask { keep_last, ch: '*' },
        OperatorArg::Hash => {
            let key = key.ok_or("`--operator hash` cần `--key`")?;
            Operator::Hash {
                key: key.as_bytes().to_vec(),
                len: 8,
            }
        }
        OperatorArg::Pseudonymize => Operator::Pseudonymize {
            key: key.map(|k| k.as_bytes().to_vec()),
        },
    })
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
    for f in found {
        let line = text[..f.start].matches('\n').count() + 1;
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
