//! Đo thời gian từng khâu của `analyze`, để biết khâu nào chậm.
//!
//! Criterion chỉ đo toàn bộ `analyze`; khi thông lượng không đạt mục tiêu thì
//! cần biết thời gian nằm ở đâu. Chạy:
//!
//! ```text
//! cargo test -p vietpii --release profile_stages -- --ignored --nocapture
//! ```

#[cfg(test)]
mod tests {
    use crate::recognizers::{self, Doc};
    use crate::{context::Context, finding::Finding, normalize::Normalized};
    use std::time::Instant;

    fn corpus(target: usize) -> String {
        let mut g = vietpii_gen::Generator::new(7);
        let mut s = String::with_capacity(target + 4096);
        while s.len() < target {
            s.push_str(&g.sample().text);
            s.push_str("\n\n");
        }
        s
    }

    #[test]
    #[ignore = "đo hiệu năng, không phải kiểm tra đúng/sai"]
    fn profile_stages() {
        let text = corpus(2 * 1024 * 1024);
        let mb = text.len() as f64 / (1024.0 * 1024.0);
        let mut rows: Vec<(&str, f64)> = Vec::new();

        macro_rules! time {
            ($name:expr, $body:expr) => {{
                let t = Instant::now();
                let out = $body;
                rows.push(($name, t.elapsed().as_secs_f64()));
                out
            }};
        }

        let (norm, spans) = time!("normalize", Normalized::scan(&text, false));
        let ctx = time!("context scan", Context::scan(&text, &norm));
        let runs = time!("digit_runs", recognizers::digit_runs(&text, &ctx));
        let words = time!("words", recognizers::words(&text, &norm, &spans));

        let doc = Doc {
            text: &text,
            norm: &norm,
            ctx: &ctx,
            runs: &runs,
            words: &words,
        };
        let mut all: Vec<Finding> = Vec::new();
        for r in recognizers::all() {
            let t = Instant::now();
            let mut out = Vec::new();
            r.recognize(&doc, &mut out);
            rows.push((r.name(), t.elapsed().as_secs_f64()));
            all.extend(out);
        }
        let n_raw = all.len();
        let resolved = time!("resolve_overlaps", crate::finding::resolve_overlaps(all));

        // Mẫu regex chiếm phần lớn thời gian: tách ra đo từng mẫu.
        let per_pattern = crate::recognizers::pattern::time_each(&text);

        let total: f64 = rows.iter().map(|(_, s)| *s).sum();
        eprintln!(
            "\n{:.2} MB, {} ứng viên -> {} kết quả, {} hit từ khóa, {} dãy số, {} token\n",
            mb,
            n_raw,
            resolved.len(),
            ctx.hit_count(),
            runs.len(),
            words.len()
        );
        eprintln!("{:<18}{:>10}{:>10}{:>9}", "KHÂU", "ms", "MB/s", "%");
        for (name, secs) in &rows {
            eprintln!(
                "{:<18}{:>10.1}{:>10.1}{:>8.1}%",
                name,
                secs * 1000.0,
                mb / secs,
                100.0 * secs / total
            );
        }
        eprintln!("{:<18}{:>10.1}{:>10.1}", "TỔNG", total * 1000.0, mb / total);
        eprintln!("\nTừng mẫu regex:");
        for (name, secs, n) in &per_pattern {
            eprintln!(
                "{:<18}{:>10.1}{:>10.1}   {} khớp",
                name,
                secs * 1000.0,
                mb / secs,
                n
            );
        }
    }
}
