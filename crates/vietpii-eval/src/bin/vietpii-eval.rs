//! CLI đánh giá: `vietpii-eval -n 5000 --md report.md --json report.json`

use clap::Parser;
use std::collections::BTreeMap;
use std::process::ExitCode;
use vietpii::{Engine, Entity};
use vietpii_eval::{MistakeKind, Report, evaluate, recall_regressions};
use vietpii_gen::Generator;

#[derive(Parser)]
#[command(
    name = "vietpii-eval",
    about = "Đo precision/recall/F1 và tốc độ của vietpii",
    version
)]
struct Args {
    /// Số mẫu.
    #[arg(short = 'n', long, default_value_t = 5000)]
    count: usize,

    /// Seed của bộ sinh dữ liệu.
    #[arg(long, default_value_t = 42)]
    seed: u64,

    /// Ngưỡng điểm.
    #[arg(long, default_value_t = vietpii::DEFAULT_THRESHOLD)]
    threshold: f32,

    /// Giải percent-encoding trước khi quét (`%20`, `%E1%BA%A7`).
    ///
    /// Mặc định **tắt**, giống CLI: engine mặc định không giải, nên bật sẵn ở
    /// đây thì mọi con số báo ra sẽ cao hơn cái người dùng thật nhận được, và
    /// file nền hết so sánh được. Bật khi muốn đo riêng phần recall mất vì
    /// query string và log đã mã hóa.
    #[arg(long)]
    decode_percent: bool,

    /// Thư mục mô hình NER (`model.onnx`, `tokenizer.json`, `labels.txt`).
    ///
    /// Bỏ trống = chỉ dùng luật. Cần biên dịch với `--features ner`, và biến môi
    /// trường `ORT_DYLIB_PATH` trỏ tới libonnxruntime.
    #[arg(long)]
    ner: Option<String>,

    /// Chỉ đánh giá những thực thể này (mặc định: bộ che sẵn).
    #[arg(long, value_delimiter = ',')]
    entities: Option<Vec<String>>,

    /// Ghi báo cáo JSON ra file.
    #[arg(long)]
    json: Option<String>,

    /// Ghi bảng markdown ra file (để comment vào PR). Bỏ đường dẫn thì in ra stdout.
    #[arg(long, num_args = 0..=1, default_missing_value = "-")]
    md: Option<String>,

    /// So với báo cáo nền; thoát khác 0 nếu recall tụt quá ngưỡng.
    #[arg(long)]
    baseline: Option<String>,

    /// Ghi báo cáo ra file để dùng làm **nền** cho những lần sau.
    ///
    /// Giống `--json` nhưng xoá hai trường đo thời gian, vì thông lượng phụ
    /// thuộc máy đang đo: để nguyên thì file nền đổi sau mỗi lần chạy dù chất
    /// lượng không đổi. Xem `Report::as_baseline`.
    #[arg(long)]
    baseline_out: Option<String>,

    /// Mức tụt recall tối đa cho phép, theo đơn vị tuyệt đối (0.01 = 1 điểm).
    #[arg(long, default_value_t = 0.01)]
    max_recall_drop: f64,

    /// In tối đa bao nhiêu ví dụ bỏ sót / báo thừa cho mỗi thực thể.
    #[arg(long, default_value_t = 0)]
    show_mistakes: usize,

    /// Chấm trên bộ dữ liệu **viết tay** trong thư mục này thay vì dữ liệu sinh.
    ///
    /// Mỗi file `.txt` một nhóm, PII đánh dấu `[[NHÃN|giá trị]]`. Điểm trên bộ
    /// này thường thấp hơn trên dữ liệu sinh — vì bộ sinh và bộ nhận dùng chung
    /// giả định, còn dữ liệu viết tay thì không.
    #[arg(long)]
    external: Option<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let entities: Vec<Entity> = match &args.entities {
        Some(list) => match list.iter().map(|s| s.parse::<Entity>()).collect() {
            Ok(v) => v,
            Err(e) => {
                eprintln!("lỗi: {e}");
                return ExitCode::from(2);
            }
        },
        None => Entity::default_set(),
    };

    // `mut` chỉ cần khi bật feature `ner`; không có nó thì clippy báo thừa.
    #[cfg_attr(not(feature = "ner"), allow(unused_mut))]
    let mut builder = Engine::builder()
        .entities(entities)
        .threshold(args.threshold)
        .decode_percent_encoding(args.decode_percent);

    #[cfg(feature = "ner")]
    if let Some(dir) = &args.ner {
        match vietpii::ner::OnnxNer::from_dir(dir) {
            Ok(model) => builder = builder.ner(model),
            Err(e) => {
                eprintln!("không nạp được mô hình NER từ {dir}: {e}");
                return ExitCode::from(2);
            }
        }
    }
    #[cfg(not(feature = "ner"))]
    if args.ner.is_some() {
        eprintln!("--ner cần biên dịch với `--features ner`");
        return ExitCode::from(2);
    }

    let engine = match builder.build() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("lỗi: {e}");
            return ExitCode::from(2);
        }
    };

    let samples = match args.external.as_deref() {
        None => {
            eprintln!("sinh {} mẫu (seed {})...", args.count, args.seed);
            Generator::new(args.seed).samples(args.count)
        }
        Some(dir) => {
            let groups = match vietpii_eval::external::load_dir(std::path::Path::new(dir)) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("lỗi đọc {dir}: {e}");
                    return ExitCode::from(2);
                }
            };
            eprintln!("bộ dữ liệu viết tay: {dir}");
            // Chấm từng file riêng trước: một con số gộp giấu mất chuyện
            // "mẫu âm thì hoàn hảo mà tên dân tộc thiểu số thì trượt sạch".
            for (name, s) in &groups {
                let (r, _) = evaluate(&engine, s, args.seed, args.threshold);
                let gold = r.micro_strict.tp + r.micro_strict.fn_;
                eprintln!(
                    "  {name:24} {:4} mẫu · {gold:4} nhãn · P {:.3} R {:.3} F1 {:.3}",
                    s.len(),
                    r.micro_strict.precision(),
                    r.micro_strict.recall(),
                    r.micro_strict.f1()
                );
            }
            eprintln!();
            groups.into_iter().flat_map(|(_, s)| s).collect()
        }
    };

    let (report, mistakes) = evaluate(&engine, &samples, args.seed, args.threshold);

    match args.md.as_deref() {
        Some("-") => println!("{}", report.markdown()),
        Some(path) => {
            if let Err(e) = std::fs::write(path, report.markdown()) {
                eprintln!("không ghi được {path}: {e}");
                return ExitCode::from(2);
            }
            eprintln!("đã ghi {path}");
            print!("{}", plain_table(&report));
        }
        None => print!("{}", plain_table(&report)),
    }

    if args.show_mistakes > 0 {
        let mut by: BTreeMap<(MistakeKind, Entity), Vec<&vietpii_eval::Mistake>> = BTreeMap::new();
        for m in &mistakes {
            by.entry((m.kind, m.entity)).or_default().push(m);
        }
        println!("\n--- ví dụ lỗi ---");
        for ((kind, entity), list) in by {
            let label = match kind {
                MistakeKind::Missed => "BỎ SÓT",
                MistakeKind::Spurious => "BÁO THỪA",
            };
            println!("\n[{label}] {} ({} lần)", entity.label(), list.len());
            for m in list.iter().take(args.show_mistakes) {
                let ctx = m.sample.replace('\n', " ⏎ ");
                let ctx = if ctx.chars().count() > 120 {
                    ctx.chars().take(120).collect::<String>() + "…"
                } else {
                    ctx
                };
                match m.score {
                    Some(s) => println!("  {:?} (điểm {s:.2})  ⟵  {ctx}", m.text),
                    None => println!("  {:?}  ⟵  {ctx}", m.text),
                }
            }
        }
    }

    if let Some(path) = &args.json {
        match serde_json::to_string_pretty(&report) {
            Ok(j) => {
                if let Err(e) = std::fs::write(path, j) {
                    eprintln!("không ghi được {path}: {e}");
                    return ExitCode::from(2);
                }
                eprintln!("đã ghi {path}");
            }
            Err(e) => {
                eprintln!("không serialize được báo cáo: {e}");
                return ExitCode::from(2);
            }
        }
    }

    if let Some(path) = &args.baseline {
        let base: Report = match std::fs::read_to_string(path).map(|s| serde_json::from_str(&s)) {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                eprintln!("báo cáo nền {path} không đọc được: {e}");
                return ExitCode::from(2);
            }
            Err(e) => {
                eprintln!("không mở được {path}: {e}");
                return ExitCode::from(2);
            }
        };
        let regs = recall_regressions(&base, &report, args.max_recall_drop);
        if !regs.is_empty() {
            eprintln!("\nRECALL TỤT quá {:.3}:", args.max_recall_drop);
            for (e, before, after) in regs {
                eprintln!("  {e}: {before:.3} -> {after:.3}");
            }
            return ExitCode::FAILURE;
        }
        eprintln!(
            "không có thực thể nào tụt recall quá {:.3}",
            args.max_recall_drop
        );
    }

    // Thứ tự ở đây là load-bearing: ghi file nền phải nằm **sau** khối so sánh
    // ở trên. Đảo lại thì `--baseline b.json --baseline-out b.json` ghi đè file
    // nền trước khi đọc nó, cổng chất lượng tự so với chính mình và **luôn
    // xanh** — hỏng lặng lẽ, đúng loại hỏng mà cổng này sinh ra để chặn. Còn
    // nằm sau thì mọi `return` ở trên đã thoát trước, nên recall tụt quá ngưỡng
    // không bao giờ được ghi thành nền mới.
    if let Some(path) = &args.baseline_out {
        match serde_json::to_string_pretty(&report.as_baseline()) {
            Ok(j) => {
                if let Err(e) = std::fs::write(path, j) {
                    eprintln!("không ghi được {path}: {e}");
                    return ExitCode::from(2);
                }
                eprintln!("đã ghi báo cáo nền {path}");
            }
            Err(e) => {
                eprintln!("không serialize được báo cáo nền: {e}");
                return ExitCode::from(2);
            }
        }
    }

    ExitCode::SUCCESS
}

fn plain_table(r: &Report) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "{} mẫu · seed {} · ngưỡng {:.2} · {}\n\n",
        r.samples,
        r.seed,
        r.threshold,
        if r.ner {
            "có NER"
        } else {
            "chỉ dùng luật"
        }
    ));
    out.push_str(&format!(
        "{:<18}{:>7}{:>8}{:>8}{:>8}{:>9}{:>9}\n",
        "THỰC THỂ", "VÀNG", "P", "R", "F1", "R(phần)", "F1(phần)"
    ));
    out.push_str(&"-".repeat(67));
    out.push('\n');
    for e in &r.per_entity {
        out.push_str(&format!(
            "{:<18}{:>7}{:>8.3}{:>8.3}{:>8.3}{:>9.3}{:>9.3}\n",
            e.entity,
            e.strict.support(),
            e.strict.precision(),
            e.strict.recall(),
            e.strict.f1(),
            e.partial.recall(),
            e.partial.f1(),
        ));
    }
    out.push_str(&"-".repeat(67));
    out.push('\n');
    out.push_str(&format!(
        "{:<18}{:>7}{:>8.3}{:>8.3}{:>8.3}{:>9.3}{:>9.3}\n",
        "micro",
        r.micro_strict.support(),
        r.micro_strict.precision(),
        r.micro_strict.recall(),
        r.micro_strict.f1(),
        r.micro_partial.recall(),
        r.micro_partial.f1(),
    ));
    out.push_str(&format!(
        "\nmacro F1 {:.3} · macro recall {:.3}\n{:.1} MB/s ({:.0} ms cho {:.2} MB, {} nhân)\n",
        r.macro_f1_strict,
        r.macro_recall_strict,
        r.mb_per_sec,
        r.analyze_ms,
        r.bytes as f64 / 1e6,
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
    ));
    out
}
