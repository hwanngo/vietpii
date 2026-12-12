//! CLI sinh dữ liệu: `vietpii-generator -n 5000 --seed 42 -o out.jsonl`

use clap::Parser;
use std::io::{BufWriter, Write};
use vietpii_gen::Generator;

#[derive(Parser)]
#[command(
    name = "vietpii-generator",
    about = "Sinh dữ liệu test/train tổng hợp cho vietpii (không dùng dữ liệu thật)",
    version
)]
struct Args {
    /// Số mẫu cần sinh.
    #[arg(short = 'n', long, default_value_t = 2000)]
    count: usize,

    /// Seed; cùng seed cho đúng cùng bộ dữ liệu.
    #[arg(long, default_value_t = 42)]
    seed: u64,

    /// File ra; mặc định ghi ra stdout.
    #[arg(short, long)]
    out: Option<String>,

    /// Thêm `tokens` và `labels` dạng BIO cho fine-tune NER.
    #[arg(long)]
    bio: bool,

    /// Tỉ lệ địa chỉ dùng tên đơn vị hành chính sau sắp xếp 2025.
    #[arg(long, default_value_t = 0.4)]
    post2025: f64,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let mut generator = Generator::new(args.seed);
    generator.post_2025_ratio = args.post2025;

    let stdout = std::io::stdout();
    let sink: Box<dyn Write> = match &args.out {
        Some(path) => Box::new(std::fs::File::create(path)?),
        None => Box::new(stdout.lock()),
    };
    let mut w = BufWriter::new(sink);

    for _ in 0..args.count {
        let s = generator.sample();
        let mut v = serde_json::to_value(&s).expect("Sample serialize được");
        if args.bio {
            let (tokens, labels) = s.bio();
            v["tokens"] = serde_json::json!(tokens);
            v["labels"] = serde_json::json!(labels);
        }
        writeln!(w, "{v}")?;
    }
    w.flush()
}
