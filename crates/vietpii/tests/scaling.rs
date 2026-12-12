//! `analyze` phải tuyến tính theo độ dài văn bản.
//!
//! Bộ đo chất lượng đưa vào **nhiều mẫu nhỏ**, nên một chi phí bậc hai *theo
//! từng tài liệu* không hiện ra ở đó — nó chỉ hiện khi một tài liệu lớn đi qua
//! `analyze` một lần. Test này canh đúng chỗ đó.

use std::time::Instant;

fn corpus(target: usize, seed: u64) -> String {
    let mut g = vietpii_gen::Generator::new(seed);
    let mut s = String::with_capacity(target + 4096);
    while s.len() < target {
        s.push_str(&g.sample().text);
        s.push_str("\n\n");
    }
    s
}

#[test]
#[ignore = "phép đo thời gian; chạy với --release -- --ignored --nocapture"]
fn analyze_scales_linearly_with_input_size() {
    let engine = vietpii::Engine::rules_only();
    let mut prev: Option<(usize, f64)> = None;
    println!("\n{:>9} {:>10} {:>10} {:>8}", "byte", "ms", "MB/s", "×");
    for kb in [32usize, 64, 128, 256, 512] {
        let text = corpus(kb * 1024, 7);
        let t0 = Instant::now();
        let n = engine.analyze(&text).len();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let mbs = text.len() as f64 / 1e6 / (ms / 1000.0);
        let ratio = prev.map(|(pl, pms)| (ms / pms) / (text.len() as f64 / pl as f64));
        println!(
            "{:>9} {ms:>10.1} {mbs:>10.2} {:>8}",
            text.len(),
            ratio.map_or("-".to_string(), |r| format!("{r:.2}")),
        );
        let _ = n;
        prev = Some((text.len(), ms));
    }
    println!(
        "\ncột × là (thời gian tăng) / (kích thước tăng): ~1,0 là tuyến tính, \
         ~2,0 là bậc hai\n"
    );
}
