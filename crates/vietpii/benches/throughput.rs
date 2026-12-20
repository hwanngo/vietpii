//! Đo thông lượng và độ trễ.
//!
//! Chạy: `cargo bench -p vietpii`
//!
//! Mục tiêu của kế hoạch 0.1: chế độ chỉ-luật xử lý **≥ 50 MB/s trên một nhân**.
//! Bench này chạy một luồng (không bật feature `parallel`), nên con số đọc được
//! là con số cho mục tiêu đó. `vietpii-eval` đo trên nhiều nhân và dùng để theo
//! dõi chất lượng, không phải tốc độ một nhân.

use criterion::{BatchSize, Criterion, Throughput, criterion_group, criterion_main};
use std::hint::black_box;
use vietpii::{Engine, Operator};

/// Khối văn bản **dày PII**: mọi câu đều chứa thực thể.
///
/// Đây là trường hợp xấu nhất — khoảng một thực thể mỗi 50 byte. Dùng để so
/// sánh giữa các lần sửa, không phải để quảng cáo con số.
fn corpus(target: usize, seed: u64) -> String {
    let mut g = vietpii_gen::Generator::new(seed);
    let mut s = String::with_capacity(target + 4096);
    while s.len() < target {
        s.push_str(&g.sample().text);
        s.push_str("\n\n");
    }
    s
}

/// Văn xuôi tiếng Việt thưa PII: khoảng một câu có thực thể trong hai mươi câu.
///
/// Gần với dữ liệu thật hơn — email, log ứng dụng, tài liệu nội bộ — nên đây là
/// con số nên trích dẫn khi nói về thông lượng.
fn sparse_corpus(target: usize, seed: u64) -> String {
    const FILLER: &[&str] = &[
        "Công việc tuần này tập trung vào việc rà soát lại toàn bộ quy trình nội bộ.",
        "Chúng tôi đã hoàn thành phần khảo sát và đang chờ phản hồi từ bộ phận liên quan.",
        "Báo cáo quý sẽ được trình bày trong cuộc họp vào thứ Năm tuần sau.",
        "Hệ thống hoạt động ổn định, không ghi nhận sự cố nào đáng kể trong kỳ.",
        "Đề nghị các đơn vị gửi số liệu trước ngày cuối tháng để kịp tổng hợp.",
        "Phần mềm đã được cập nhật lên bản mới nhất và chạy thử nghiệm trong hai ngày.",
        "Kết quả cho thấy hiệu suất tăng nhẹ so với cùng kỳ năm trước.",
        "Nội dung chi tiết đã được lưu trong thư mục chung của phòng.",
    ];
    let mut g = vietpii_gen::Generator::new(seed);
    let mut s = String::with_capacity(target + 4096);
    let mut i = 0usize;
    while s.len() < target {
        if i % 20 == 19 {
            s.push_str(&g.sample().text);
        } else {
            s.push_str(FILLER[i % FILLER.len()]);
        }
        s.push('\n');
        i += 1;
    }
    s
}

fn bench_analyze(c: &mut Criterion) {
    let engine = Engine::rules_only();
    let text = corpus(2 * 1024 * 1024, 1);

    let mut g = c.benchmark_group("analyze");
    g.throughput(Throughput::Bytes(text.len() as u64));
    g.bench_function("dense_2mb", |b| {
        b.iter(|| black_box(engine.analyze(black_box(&text))).len())
    });
    g.finish();

    // Cùng kích thước, mật độ PII thực tế.
    let sparse = sparse_corpus(2 * 1024 * 1024, 11);
    let mut g = c.benchmark_group("analyze");
    g.throughput(Throughput::Bytes(sparse.len() as u64));
    g.bench_function("sparse_2mb", |b| {
        b.iter(|| black_box(engine.analyze(black_box(&sparse))).len())
    });
    g.finish();
}

/// Hai khâu nền: chuẩn hóa và bỏ dấu.
///
/// `normalize` nay đo **cả việc tách token**: hai khâu ấy đi chung một lượt, vì
/// cả hai duyệt đúng một dãy ký tự. Nên đừng so thẳng con số này với bản ghi
/// trước 12/2026, lúc chúng còn là hai lượt riêng.
fn bench_stages(c: &mut Criterion) {
    let text = corpus(1024 * 1024, 2);
    let mut g = c.benchmark_group("stages");
    g.throughput(Throughput::Bytes(text.len() as u64));
    g.bench_function("normalize", |b| {
        b.iter(|| black_box(vietpii::normalize::Normalized::new(black_box(&text))).len())
    });
    g.bench_function("fold", |b| {
        b.iter(|| black_box(vietpii::normalize::fold(black_box(&text))).len())
    });
    g.finish();
}

fn bench_redact(c: &mut Criterion) {
    let engine = Engine::rules_only();
    let text = corpus(512 * 1024, 3);

    let mut g = c.benchmark_group("redact");
    g.throughput(Throughput::Bytes(text.len() as u64));
    g.bench_function("pseudonymize", |b| {
        b.iter(|| {
            black_box(engine.redact(black_box(&text), &Operator::Pseudonymize { key: None }))
                .text
                .len()
        })
    });
    g.bench_function("hash", |b| {
        let op = Operator::Hash {
            key: b"benchmark-key".to_vec(),
            len: 8,
        };
        b.iter(|| black_box(engine.redact(black_box(&text), &op)).text.len())
    });
    g.finish();
}

/// Độ trễ cho một tin nhắn ngắn: đây là con số mà một API gateway cảm nhận được.
fn bench_latency(c: &mut Criterion) {
    let engine = Engine::rules_only();
    let messages: Vec<String> = vietpii_gen::Generator::new(4)
        .samples(256)
        .into_iter()
        .map(|s| s.text)
        .collect();

    let mut g = c.benchmark_group("latency");
    g.bench_function("one_message", |b| {
        let mut i = 0usize;
        b.iter(|| {
            i = (i + 1) % messages.len();
            black_box(engine.analyze(black_box(&messages[i]))).len()
        })
    });
    g.bench_function("build_engine", |b| {
        b.iter_batched(
            || (),
            |()| black_box(Engine::rules_only()),
            BatchSize::SmallInput,
        )
    });
    g.finish();
}

criterion_group!(
    benches,
    bench_analyze,
    bench_stages,
    bench_redact,
    bench_latency
);
criterion_main!(benches);
